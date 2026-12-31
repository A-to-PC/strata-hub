// Strata Hub: one window for every Klipper printer on the network.
// The network side lives here (Rust) so the app does not depend on each
// printer's Moonraker CORS setting: probing a printer, scanning the local
// network, reading its camera list and its print status.
//
// Our own code (Jason, 31/12/2026).
use futures::stream::{self, StreamExt};
use serde::{Deserialize, Serialize};
use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

fn client(timeout_ms: u64) -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_millis(timeout_ms))
        .connect_timeout(Duration::from_millis(timeout_ms.min(1500)))
        .no_proxy()
        .build()
        .expect("http client")
}

/// "192.168.1.5", "printer.local:8080", "http://x/" -> ("x", Some(port))
fn split_host(input: &str) -> (String, Option<u16>) {
    let s = input.trim();
    let s = s
        .strip_prefix("http://")
        .or_else(|| s.strip_prefix("https://"))
        .unwrap_or(s);
    let s = s.split('/').next().unwrap_or("");
    match s.rsplit_once(':') {
        Some((h, p)) if !h.contains(':') => match p.parse::<u16>() {
            Ok(port) => (h.to_string(), Some(port)),
            Err(_) => (s.to_string(), None),
        },
        _ => (s.to_string(), None),
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct WebUi {
    kind: String, // dashboard | mainsail | fluidd | other
    label: String,
    url: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct Probe {
    host: String,
    moonraker: String,
    name: String,
    klippy_state: String,
    uis: Vec<WebUi>,
}

async fn moonraker_info(c: &reqwest::Client, base: &str) -> Option<serde_json::Value> {
    let r = c.get(format!("{base}/server/info")).send().await.ok()?;
    if !r.status().is_success() {
        return None;
    }
    let v: serde_json::Value = r.json().await.ok()?;
    v.get("result").cloned()
}

/// The Moonraker this host answers on: its own port (7125), or the web
/// page's port where nginx passes /server/ through.
async fn find_moonraker(c: &reqwest::Client, host: &str, port: Option<u16>) -> Option<(String, serde_json::Value)> {
    let mut ports: Vec<u16> = Vec::new();
    if let Some(p) = port {
        ports.push(p);
    }
    for p in [7125u16, 80] {
        if !ports.contains(&p) {
            ports.push(p);
        }
    }
    for p in ports {
        let base = if p == 80 { format!("http://{host}") } else { format!("http://{host}:{p}") };
        if let Some(info) = moonraker_info(c, &base).await {
            return Some((base, info));
        }
    }
    None
}

fn title_of(html: &str) -> String {
    let lower = html.to_lowercase();
    if let (Some(a), Some(b)) = (lower.find("<title>"), lower.find("</title>")) {
        if b > a + 7 {
            return html[a + 7..b].trim().to_string();
        }
    }
    String::new()
}

/// Which web pages this printer serves, by the page's own title. Ports used
/// by Strata (80-83) and the usual Klipper images (4408/4409, 8080-8081).
async fn find_uis(c: &reqwest::Client, host: &str) -> Vec<WebUi> {
    let ports = [82u16, 80, 81, 83, 4408, 4409, 8081];
    let found = stream::iter(ports)
        .map(|p| {
            let c = c.clone();
            let url = if p == 80 { format!("http://{host}/") } else { format!("http://{host}:{p}/") };
            async move {
                let r = c.get(&url).send().await.ok()?;
                if !r.status().is_success() {
                    return None;
                }
                let body = r.text().await.ok()?;
                let t = title_of(&body).to_lowercase();
                let (kind, label) = if t.contains("strata dashboard") || body.contains("Strata Dashboard") {
                    ("dashboard", "Strata Dashboard")
                } else if t.contains("mainsail") || body.contains("mainsail") && body.contains("id=\"app\"") {
                    ("mainsail", "Mainsail")
                } else if t.contains("fluidd") || body.to_lowercase().contains("fluidd") {
                    ("fluidd", "Fluidd")
                } else {
                    return None;
                };
                Some((p, WebUi { kind: kind.into(), label: label.into(), url }))
            }
        })
        .buffer_unordered(8)
        .filter_map(|x| async move { x })
        .collect::<Vec<_>>()
        .await;
    let mut found = found;
    found.sort_by_key(|(p, _)| ports.iter().position(|q| q == p).unwrap_or(99));
    // One entry per kind: Strata puts Mainsail on 80 and 83, keep the first.
    let mut out: Vec<WebUi> = Vec::new();
    for (_, ui) in found {
        if !out.iter().any(|u| u.kind == ui.kind) {
            out.push(ui);
        }
    }
    out
}

async fn printer_name(c: &reqwest::Client, base: &str) -> Option<String> {
    // Mainsail's and Fluidd's own printer name, if the owner set one.
    for (ns, path) in [("mainsail", "/general/printername"), ("fluidd", "/uiSettings/general/instanceName")] {
        let url = format!("{base}/server/database/item?namespace={ns}");
        if let Ok(r) = c.get(&url).send().await {
            if let Ok(v) = r.json::<serde_json::Value>().await {
                if let Some(s) = v.pointer(&format!("/result/value{path}")).and_then(|x| x.as_str()) {
                    if !s.trim().is_empty() {
                        return Some(s.trim().to_string());
                    }
                }
            }
        }
    }
    let r = c.get(format!("{base}/printer/info")).send().await.ok()?;
    let v: serde_json::Value = r.json().await.ok()?;
    v.pointer("/result/hostname").and_then(|x| x.as_str()).map(|s| s.to_string())
}

async fn probe_inner(input: &str, timeout_ms: u64, full: bool) -> Option<Probe> {
    let (host, port) = split_host(input);
    if host.is_empty() {
        return None;
    }
    let c = client(timeout_ms);
    let (base, info) = find_moonraker(&c, &host, port).await?;
    let klippy_state = info.get("klippy_state").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let (uis, name) = if full {
        let c2 = client(3000);
        (find_uis(&c2, &host).await, printer_name(&c2, &base).await.unwrap_or_else(|| host.clone()))
    } else {
        (Vec::new(), printer_name(&c, &base).await.unwrap_or_else(|| host.clone()))
    };
    Some(Probe { host, moonraker: base, name, klippy_state, uis })
}

#[tauri::command]
async fn probe_printer(host: String) -> Result<Probe, String> {
    probe_inner(&host, 4000, true)
        .await
        .ok_or_else(|| format!("No Klipper printer (Moonraker) answered at {host}"))
}

fn local_subnets() -> Vec<Ipv4Addr> {
    let mut nets = Vec::new();
    if let Ok(list) = local_ip_address::list_afinet_netifas() {
        for (_, ip) in list {
            if let IpAddr::V4(v4) = ip {
                let o = v4.octets();
                let private = o[0] == 10 || (o[0] == 172 && (16..=31).contains(&o[1])) || (o[0] == 192 && o[1] == 168);
                if private && !v4.is_loopback() {
                    let net = Ipv4Addr::new(o[0], o[1], o[2], 0);
                    if !nets.contains(&net) {
                        nets.push(net);
                    }
                }
            }
        }
    }
    nets
}

/// Every Moonraker on the local /24 networks (port 7125, then 80).
#[tauri::command]
async fn scan_network() -> Result<Vec<Probe>, String> {
    let mut hosts = Vec::new();
    for net in local_subnets() {
        let o = net.octets();
        for i in 1..255u8 {
            hosts.push(format!("{}.{}.{}.{}", o[0], o[1], o[2], i));
        }
    }
    let found = stream::iter(hosts)
        .map(|h| async move { probe_inner(&h, 900, false).await })
        .buffer_unordered(256)
        .filter_map(|x| async move { x })
        .collect::<Vec<_>>()
        .await;
    let mut found = found;
    found.sort_by(|a, b| a.host.cmp(&b.host));
    Ok(found)
}

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct Camera {
    name: String,
    service: String,
    stream_url: String,
    snapshot_url: String,
    rotation: i64,
    flip_horizontal: bool,
    flip_vertical: bool,
}

fn absolute(url: &str, web_base: &str) -> String {
    if url.starts_with("http://") || url.starts_with("https://") || url.is_empty() {
        url.to_string()
    } else if url.starts_with("//") {
        format!("http:{url}")
    } else if url.starts_with('/') {
        format!("{}{}", web_base.trim_end_matches('/'), url)
    } else {
        format!("{}/{}", web_base.trim_end_matches('/'), url)
    }
}

/// The printer's cameras from Moonraker, with relative URLs made absolute
/// against the printer's web page (where /webcam/ is proxied).
#[tauri::command]
async fn cameras(moonraker: String, web_base: String) -> Result<Vec<Camera>, String> {
    let c = client(4000);
    let r = c
        .get(format!("{moonraker}/server/webcams/list"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let v: serde_json::Value = r.json().await.map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    if let Some(list) = v.pointer("/result/webcams").and_then(|x| x.as_array()) {
        for w in list {
            if w.get("enabled").and_then(|x| x.as_bool()) == Some(false) {
                continue;
            }
            let s = |k: &str| w.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
            let stream_url = absolute(&s("stream_url"), &web_base);
            // the same feed listed twice (e.g. two names for one camera) shows once
            if out.iter().any(|c: &Camera| c.stream_url == stream_url) {
                continue;
            }
            out.push(Camera {
                name: s("name"),
                service: s("service"),
                stream_url,
                snapshot_url: absolute(&s("snapshot_url"), &web_base),
                rotation: w.get("rotation").and_then(|x| x.as_i64()).unwrap_or(0),
                flip_horizontal: w.get("flip_horizontal").and_then(|x| x.as_bool()).unwrap_or(false),
                flip_vertical: w.get("flip_vertical").and_then(|x| x.as_bool()).unwrap_or(false),
            });
        }
    }
    Ok(out)
}

#[derive(Serialize, Clone, Debug)]
pub struct Status {
    online: bool,
    klippy: String,
    state: String,
    progress: f64,
    filename: String,
}

/// Print state for the tab dot and the camera labels.
#[tauri::command]
async fn status(moonraker: String) -> Status {
    let c = client(2500);
    let off = Status { online: false, klippy: String::new(), state: String::new(), progress: 0.0, filename: String::new() };
    let Ok(r) = c
        .get(format!("{moonraker}/printer/objects/query?print_stats=state,filename&display_status=progress&webhooks=state"))
        .send()
        .await
    else {
        return off;
    };
    let Ok(v) = r.json::<serde_json::Value>().await else {
        return Status { online: true, klippy: "error".into(), ..off };
    };
    if v.get("result").is_none() {
        // Moonraker answers but Klipper is not ready (starting, shut down, error)
        return Status { online: true, klippy: "not ready".into(), ..off };
    }
    let st = |p: &str| v.pointer(p).and_then(|x| x.as_str()).unwrap_or("").to_string();
    Status {
        online: true,
        klippy: st("/result/status/webhooks/state"),
        state: st("/result/status/print_stats/state"),
        progress: v.pointer("/result/status/display_status/progress").and_then(|x| x.as_f64()).unwrap_or(0.0),
        filename: st("/result/status/print_stats/filename"),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![probe_printer, scan_network, cameras, status])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_are_split() {
        assert_eq!(split_host("192.168.1.5"), ("192.168.1.5".into(), None));
        assert_eq!(split_host("http://printer.local:8080/x"), ("printer.local".into(), Some(8080)));
        assert_eq!(split_host(" 10.0.0.2:7125 "), ("10.0.0.2".into(), Some(7125)));
    }

    #[test]
    fn camera_urls_become_absolute() {
        assert_eq!(absolute("/webcam/?action=stream", "http://1.2.3.4/"), "http://1.2.3.4/webcam/?action=stream");
        assert_eq!(absolute("http://cam/x", "http://1.2.3.4"), "http://cam/x");
        assert_eq!(absolute("webcam/snap", "http://1.2.3.4"), "http://1.2.3.4/webcam/snap");
    }

    #[test]
    fn titles_are_read() {
        assert_eq!(title_of("<html><head><TITLE> Mainsail </TITLE>"), "Mainsail");
        assert_eq!(title_of("<html>"), "");
    }

    /// Against real printers: STRATA_HUB_LIVE="192.168.1.50,192.168.1.51"
    /// cargo test live -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            for h in std::env::var("STRATA_HUB_LIVE").unwrap_or_default().split(',').filter(|s| !s.is_empty()) {
                let p = probe_printer(h.to_string()).await;
                println!("PROBE {h}: {}", serde_json::to_string(&p.as_ref().ok()).unwrap());
                if let Ok(p) = p {
                    let base = p.uis.iter().find(|u| u.url.ends_with(":80/") || !u.url[7..].contains(':')).map(|u| u.url.clone()).unwrap_or(format!("http://{h}/"));
                    println!("CAMS {h}: {}", serde_json::to_string(&cameras(p.moonraker.clone(), base).await.ok()).unwrap());
                    println!("STATUS {h}: {}", serde_json::to_string(&status(p.moonraker.clone()).await).unwrap());
                }
            }
            let t = std::time::Instant::now();
            let found = scan_network().await.unwrap();
            println!("SCAN {:.1}s: {}", t.elapsed().as_secs_f32(), serde_json::to_string(&found.iter().map(|p| (&p.host, &p.name)).collect::<Vec<_>>()).unwrap());
        });
    }
}
