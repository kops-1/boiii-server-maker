//! A stand-in for a home router, on this PC, for tests. The tests of `bsm.exe`
//! use this file too (`crates/bsm-app/tests/programs`), so it needs nothing else.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, UdpSocket};
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct Behaviour {
    /// Address on the internet side.
    pub outside: String,
    /// Answers error 725 to a mapping with an end time.
    pub permanent_only: bool,
    /// External ports that belong to another device.
    pub taken: Vec<u16>,
    /// Refuses every request with this UPnP error code.
    pub refuse: Option<u16>,
    /// Never closes a port again.
    pub keeps_ports: bool,
}

/// External port -> (address, port, lease) of the mappings it has.
pub type Mappings = Arc<Mutex<BTreeMap<u16, (String, u16, u32)>>>;

pub struct FakeRouter {
    pub mappings: Mappings,
    /// Where it is looked for.
    pub search: SocketAddr,
}

const SERVICE: &str = "urn:schemas-upnp-org:service:WANIPConnection:1";

fn tag(body: &str, name: &str) -> String {
    let (open, close) = (format!("<{name}>"), format!("</{name}>"));
    let from = body.find(&open).map(|i| i + open.len());
    let text = from.and_then(|f| body[f..].find(&close).map(|e| body[f..f + e].to_string()));
    text.unwrap_or_default()
}

fn action_xml(name: &str, arguments: &[&str]) -> String {
    let list: String = arguments
        .iter()
        .map(|a| format!("<argument><name>{a}</name><direction>in</direction></argument>"))
        .collect();
    format!("<action><name>{name}</name><argumentList>{list}</argumentList></action>")
}

fn soap(status: &str, inner: &str) -> (String, String) {
    let xml = format!(
        "<?xml version=\"1.0\"?><s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\"><s:Body>{inner}</s:Body></s:Envelope>"
    );
    (status.into(), xml)
}

fn fault(code: u16) -> (String, String) {
    soap(
        "500 Internal Server Error",
        &format!("<s:Fault><faultcode>s:Client</faultcode><faultstring>UPnPError</faultstring><detail><UPnPError xmlns=\"urn:schemas-upnp-org:control-1-0\"><errorCode>{code}</errorCode><errorDescription>no</errorDescription></UPnPError></detail></s:Fault>"),
    )
}

fn answer(request: &str, how: &Behaviour, mappings: &Mappings) -> (String, String) {
    if request.starts_with("GET /desc.xml") {
        let xml = format!("<?xml version=\"1.0\"?><root xmlns=\"urn:schemas-upnp-org:device-1-0\"><device><deviceType>urn:schemas-upnp-org:device:InternetGatewayDevice:1</deviceType><serviceList><service><serviceType>{SERVICE}</serviceType><serviceId>x</serviceId><controlURL>/control</controlURL><eventSubURL>/event</eventSubURL><SCPDURL>/scpd.xml</SCPDURL></service></serviceList></device></root>");
        return ("200 OK".into(), xml);
    }
    if request.starts_with("GET /scpd.xml") {
        let add = action_xml(
            "AddPortMapping",
            &[
                "NewRemoteHost",
                "NewExternalPort",
                "NewProtocol",
                "NewInternalPort",
                "NewInternalClient",
                "NewEnabled",
                "NewPortMappingDescription",
                "NewLeaseDuration",
            ],
        );
        let delete = action_xml("DeletePortMapping", &["NewRemoteHost", "NewExternalPort", "NewProtocol"]);
        let ip = action_xml("GetExternalIPAddress", &[]);
        let xml = format!("<?xml version=\"1.0\"?><scpd xmlns=\"urn:schemas-upnp-org:service-1-0\"><actionList>{add}{delete}{ip}</actionList></scpd>");
        return ("200 OK".into(), xml);
    }
    let reply = |action: &str, inner: &str| {
        soap("200 OK", &format!("<u:{action}Response xmlns:u=\"{SERVICE}\">{inner}</u:{action}Response>"))
    };
    if request.contains("#GetExternalIPAddress") {
        let inner = format!("<NewExternalIPAddress>{}</NewExternalIPAddress>", how.outside);
        return reply("GetExternalIPAddress", &inner);
    }
    if let Some(code) = how.refuse {
        return fault(code);
    }
    assert_eq!(tag(request, "NewProtocol"), "UDP");
    let external: u16 = tag(request, "NewExternalPort").parse().unwrap();
    if request.contains("#AddPortMapping") {
        let lease: u32 = tag(request, "NewLeaseDuration").parse().unwrap();
        if how.taken.contains(&external) {
            return fault(718);
        }
        if how.permanent_only && lease != 0 {
            return fault(725);
        }
        let port = tag(request, "NewInternalPort").parse().unwrap();
        mappings.lock().unwrap().insert(external, (tag(request, "NewInternalClient"), port, lease));
        return reply("AddPortMapping", "");
    }
    if how.keeps_ports {
        return fault(501);
    }
    match mappings.lock().unwrap().remove(&external) {
        Some(_) => reply("DeletePortMapping", ""),
        None => fault(714),
    }
}

/// Reads one request, headers and body.
fn read_request(stream: &mut std::net::TcpStream) -> String {
    let mut data = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        let n = stream.read(&mut buf).unwrap_or(0);
        data.extend_from_slice(&buf[..n]);
        let text = String::from_utf8_lossy(&data).to_string();
        if n == 0 {
            return text;
        }
        let Some(end) = text.find("\r\n\r\n") else { continue };
        let length = text[..end]
            .lines()
            .find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().to_string()))
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(0);
        if data.len() >= end + 4 + length {
            return text;
        }
    }
}

impl FakeRouter {
    pub fn start(how: Behaviour) -> FakeRouter {
        let mappings = Mappings::default();
        let http = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let http_port = http.local_addr().unwrap().port();
        let ssdp = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let search = ssdp.local_addr().unwrap();
        std::thread::spawn(move || {
            let mut buf = [0u8; 2048];
            loop {
                // An error is only news of an asker that is gone.
                let Ok((_, from)) = ssdp.recv_from(&mut buf) else { continue };
                let reply = format!("HTTP/1.1 200 OK\r\nST: {SERVICE}\r\nLOCATION: http://127.0.0.1:{http_port}/desc.xml\r\n\r\n");
                let _ = ssdp.send_to(reply.as_bytes(), from);
            }
        });
        let table = mappings.clone();
        std::thread::spawn(move || {
            for stream in http.incoming() {
                let Ok(mut stream) = stream else { continue };
                let request = read_request(&mut stream);
                let (status, body) = answer(&request, &how, &table);
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Type: text/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        FakeRouter { mappings, search }
    }
}
