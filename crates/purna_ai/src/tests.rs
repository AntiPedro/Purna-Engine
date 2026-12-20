use super::*;
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    time::Duration,
};
#[test]
fn protocols() {
    for (i, fixture) in [
        json!({"choices":[{"message":{"content":"yes"},"finish_reason":"stop"}]}),
        json!({"type":"message","content":[{"text":"yes"}]}),
        json!({"candidates":[{"content":{"parts":[{"text":"yes"}]},"finishReason":"STOP"}]}),
    ]
    .into_iter()
    .enumerate()
    {
        let c = Config::preset(i);
        let body = c.body(&[(true, "hi".into())]);
        if i == 2 {
            assert_eq!(body["contents"][0]["parts"][0]["text"], "hi")
        } else {
            assert_eq!(body["messages"][0]["content"], "hi")
        };
        let mut reply = Reply::default();
        assert_eq!(reply.parse(c.protocol, &fixture).unwrap(), "yes");
        assert!(reply.finish().unwrap().is_empty())
    }
}
#[test]
fn split_arguments() {
    let mut r = Reply::default();
    for s in [r#"{"actions":"["#, r#"{}]"}"#] {
        r.parse(Anthropic, &json!({"delta":{"partial_json":s}}))
            .unwrap();
    }
    r.parse(Anthropic, &json!({"type":"message_stop"})).unwrap();
    assert_eq!(r.finish().unwrap(), vec![json!({})]);
    assert!(Reply::default().finish().is_err());
}
#[test]
fn private_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings");
    Config::default().save(&path).unwrap();
    assert!(Config::load(&path).is_some());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    }
}
#[test]
fn local_retry_stream_models() {
    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    let c = Config {
        base: format!("http://{}", socket.local_addr().unwrap()),
        ..Config::default()
    };
    let server = std::thread::spawn(move || {
        for (i,body) in ["", "data: {\"choices\":[{\"delta\":{\"content\":\"ok\"},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n",r#"{"data":[{"id":"mock"}]}"#].iter().enumerate(){
let(mut s,_)=socket.accept().unwrap();let mut reader=BufReader::new(&s);let mut line=String::new();reader.read_line(&mut line).unwrap();assert!(line.contains(if i==2{"GET /models"}else{"POST /chat/completions"}));let mut n=0;loop{line.clear();reader.read_line(&mut line).unwrap();if line.trim().is_empty(){break}
if let Some(v)=line.to_lowercase().strip_prefix("content-length:"){n=v.trim().parse().unwrap()}}std::io::Read::read_exact(&mut reader,&mut vec![0;n]).unwrap();write!(s,"HTTP/1.1 {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",if i==0{"429 Busy"}else{"200 OK"},body.len(),body).unwrap();}
    });
    let job = Job::start(c.clone(), Some(vec![(true, "test".into())]));
    let timeout = Duration::from_secs(5);
    assert!(matches!(job.events.recv_timeout(timeout),Ok(Event::Text(t)) if t=="ok"));
    assert!(matches!(
        job.events.recv_timeout(timeout),
        Ok(Event::Done(_))
    ));
    let models = Job::start(c, None);
    assert!(matches!(models.events.recv_timeout(timeout),Ok(Event::Models(m)) if m==["mock"]));
    server.join().unwrap();
}
