use std::io::{BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};

use crate::commands;
use crate::resp;
use crate::store::Store;

pub fn run(port: u16) {
    let addr = format!("127.0.0.1:{}", port);
    let listener = TcpListener::bind(&addr).unwrap_or_else(|e| {
        eprintln!("Failed to bind on {}: {}", addr, e);
        std::process::exit(1);
    });
    eprintln!("redis-rs listening on {}", addr);

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                std::thread::spawn(move || {
                    handle_client(stream);
                });
            }
            Err(e) => {
                eprintln!("Accept error: {}", e);
            }
        }
    }
}

fn handle_client(stream: TcpStream) {
    let reader = BufReader::new(stream.try_clone().unwrap_or_else(|_| {
        std::process::exit(1);
    }));
    let mut writer = stream;
    let mut store = Store::new();

    let mut buf: Vec<u8> = Vec::new();

    for byte_result in reader.bytes() {
        match byte_result {
            Ok(byte) => {
                buf.push(byte);
                let mut pos = 0;
                if let Some(value) = resp::parse(&buf, &mut pos) {
                    buf.drain(0..pos);

                    let reply = match value {
                        resp::Value::Array(args) => {
                            let strings: Vec<String> = args
                                .iter()
                                .map(|v| match v {
                                    resp::Value::Bulk(Some(s)) => s.clone(),
                                    _ => String::new(),
                                })
                                .collect();
                            commands::execute(&mut store, &strings)
                        }
                        _ => resp::Value::Error(
                            "ERR protocol error: expected array".into(),
                        ),
                    };

                    let encoded = resp::encode(&reply);
                    if writer.write_all(encoded.as_bytes()).is_err() {
                        break;
                    }
                    if writer.flush().is_err() {
                        break;
                    }
                }
            }
            Err(_) => break,
        }
    }
}
