use crate::error::AppError;
use crate::models::config::IpConfig;
use crate::models::ip_discovery::{Ipv4, Ipv6};
use crate::services::ip_discovery::{HttpIpDiscoverer, IpDiscoverer};

pub async fn run() -> Result<(), AppError> {
    let ip_config = IpConfig::from_env()?;
    let discoverer = HttpIpDiscoverer::from_config(&ip_config)?;

    let (v4, v6) = tokio::join!(discoverer.discover::<Ipv4>(), discoverer.discover::<Ipv6>());

    match (&v4, &v6) {
        (Err(_), Err(_)) => return Err(v4.unwrap_err().into()),
        _ => {
            match v4 {
                Ok(ip) => println!("IPv4: {ip}"),
                Err(_) => println!("IPv4: unavailable"),
            }
            match v6 {
                Ok(ip) => println!("IPv6: {ip}"),
                Err(_) => println!("IPv6: unavailable"),
            }
        }
    }

    Ok(())
}
