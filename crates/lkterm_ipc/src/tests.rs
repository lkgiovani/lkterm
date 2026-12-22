use super::*;

#[test]
fn request_is_one_line_of_tagged_json() {
    let request = Request::Read {
        id: 3,
        lines: Some(20),
    };
    let json = serde_json::to_string(&request).unwrap();

    assert_eq!(json, r#"{"cmd":"read","id":3,"lines":20}"#);
    assert_eq!(serde_json::from_str::<Request>(&json).unwrap(), request);
}

#[test]
fn spawn_round_trips() {
    let request = Request::Spawn(Spawn {
        parent: Some(1),
        profile: Some("Ubuntu".to_string()),
        title: Some("tests".to_string()),
        cwd: None,
        command: vec!["cargo".to_string(), "test".to_string()],
        focus: false,
        env: BTreeMap::from([("EDITOR".to_string(), "vi".to_string())]),
        split: Some(Side::Below),
    });
    let json = serde_json::to_string(&request).unwrap();

    assert!(!json.contains('\n'));
    assert_eq!(serde_json::from_str::<Request>(&json).unwrap(), request);
}

#[test]
fn a_spawn_from_an_older_lk_has_no_variables() {
    let json = r#"{"cmd":"spawn","parent":1,"title":null,"cwd":null,"command":[],"focus":false}"#;
    let Request::Spawn(spawn) = serde_json::from_str(json).unwrap() else {
        panic!("expected spawn");
    };

    assert!(spawn.env.is_empty());
    assert_eq!(spawn.split, None);
}

#[test]
fn move_names_a_place_in_the_tree() {
    let places = [
        (
            Position::Parent(2),
            r#"{"cmd":"move","id":4,"to":{"parent":2}}"#,
        ),
        (
            Position::Before(2),
            r#"{"cmd":"move","id":4,"to":{"before":2}}"#,
        ),
        (
            Position::After(2),
            r#"{"cmd":"move","id":4,"to":{"after":2}}"#,
        ),
        (Position::Root, r#"{"cmd":"move","id":4,"to":"root"}"#),
    ];
    for (to, json) in places {
        let request = Request::Move { id: 4, to };
        assert_eq!(serde_json::to_string(&request).unwrap(), json);
        assert_eq!(serde_json::from_str::<Request>(json).unwrap(), request);
    }
}

#[test]
fn a_report_of_claude_round_trips() {
    let request = Request::Agent {
        id: 2,
        report: AgentReport {
            event: AgentEvent::Done,
            session: "5f0c".to_string(),
            cwd: Some("/home/me/code".to_string()),
            env: BTreeMap::from([("CLAUDE_CONFIG_DIR".to_string(), "/c".to_string())]),
        },
    };
    let json = serde_json::to_string(&request).unwrap();

    assert!(json.contains(r#""cmd":"agent""#));
    assert!(json.contains(r#""event":"done""#));
    assert_eq!(serde_json::from_str::<Request>(&json).unwrap(), request);
}

#[test]
fn sleep_takes_the_branch_only_when_asked() {
    let json = r#"{"cmd":"sleep","id":3}"#;
    assert_eq!(
        serde_json::from_str::<Request>(json).unwrap(),
        Request::Sleep {
            id: 3,
            branch: false
        }
    );
    let state = serde_json::to_string(&NodeState::Sleeping).unwrap();
    assert_eq!(state, r#"{"kind":"sleeping"}"#);
}

#[test]
fn client_and_server_talk_over_the_socket() {
    let socket = format!("lkterm-test-{}", std::process::id());
    let server_socket = socket.clone();
    std::thread::spawn(move || {
        serve(&server_socket, |request| match request {
            Request::Status { id } => Response::Spawned { id: id + 1 },
            _ => Response::Done,
        })
        .unwrap();
    });

    // The server thread needs a moment to open the socket.
    let mut response = None;
    for _ in 0..50 {
        match request(&socket, &Request::Status { id: 41 }) {
            Ok(answer) => {
                response = Some(answer);
                break;
            }
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(20)),
        }
    }

    assert_eq!(response, Some(Response::Spawned { id: 42 }));
    assert_eq!(request(&socket, &Request::List).unwrap(), Response::Done);
}

#[test]
fn server_answers_an_invalid_request_with_an_error() {
    let socket = format!("lkterm-test-invalid-{}", std::process::id());
    let server_socket = socket.clone();
    std::thread::spawn(move || serve(&server_socket, |_| Response::Done).unwrap());

    let name = || socket.as_str().to_ns_name::<GenericNamespaced>().unwrap();
    let mut connection = None;
    for _ in 0..50 {
        match Stream::connect(name()) {
            Ok(stream) => {
                connection = Some(BufReader::new(stream));
                break;
            }
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(20)),
        }
    }
    let mut connection = connection.expect("server did not start");
    connection.get_mut().write_all(b"not json\n").unwrap();
    let mut answer = String::new();
    connection.read_line(&mut answer).unwrap();

    let response: Response = serde_json::from_str(&answer).unwrap();
    assert!(matches!(response, Response::Error { .. }));
}
