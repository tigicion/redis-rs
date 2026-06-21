use std::env;

fn main() {
    let port: u16 = env::var("PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(6399);
    redis_rs::server::run(port);
}
