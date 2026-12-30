use super::*;
#[cfg(unix)]
use zetta_sync::RecoverPoison as _;

#[test]
fn incompatible_endpoint_blocks_startup_only_while_live() {
    let directory = tempfile::tempdir().unwrap();
    let socket_path = directory.path().join("zmux.sock");
    Endpoint {
        version: crate::transport::ENDPOINT_VERSION + 1,
        protocol_version: PROTOCOL_VERSION,
        process_id: 4242,
        socket_path: socket_path.clone(),
        token: "test-token".into(),
    }
    .write(&directory.path().join("zmux.json"))
    .unwrap();

    assert!(
        Client::connect_existing_at(directory.path())
            .unwrap()
            .is_none()
    );
    let _listener = crate::transport::Listener::bind(&socket_path).unwrap();
    for result in [
        Client::connect_ready_at(directory.path()),
        Client::connect_for_upgrade_at(directory.path()),
    ] {
        let Err(error) = result else {
            panic!("a live incompatible daemon must prevent a second startup");
        };
        let message = format!("{error:#}");
        assert!(message.contains("4242"), "{message}");
        assert!(message.contains("unsupported version"), "{message}");
    }
}

#[test]
fn an_acknowledged_upgrade_accepts_peer_disconnects_but_not_other_failures() {
    struct Reader(VecDeque<io::Result<usize>>);
    impl io::Read for Reader {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            self.0
                .pop_front()
                .expect("unexpected extra read while waiting for upgrade close")
        }
    }
    for (kind, closed) in [
        (io::ErrorKind::ConnectionReset, true),
        (io::ErrorKind::ConnectionAborted, true),
        (io::ErrorKind::BrokenPipe, true),
        (io::ErrorKind::UnexpectedEof, true),
        (io::ErrorKind::TimedOut, false),
        (io::ErrorKind::WouldBlock, false),
        (io::ErrorKind::PermissionDenied, false),
    ] {
        let reader = Reader(VecDeque::from([Err(io::Error::from(kind))]));
        assert_eq!(
            Client::wait_for_upgrade_disconnect(reader).is_ok(),
            closed,
            "{kind:?}"
        );
    }
    assert!(
        Client::wait_for_upgrade_disconnect(Reader(VecDeque::from([
            Err(io::Error::from(io::ErrorKind::Interrupted)),
            Ok(0),
        ])))
        .is_ok()
    );
    assert!(Client::wait_for_upgrade_disconnect(&b""[..]).is_ok());
    assert!(Client::wait_for_upgrade_disconnect(&b"unexpected data"[..]).is_err());
}

#[cfg(unix)]
#[test]
fn ready_connection_requires_a_successful_ping() {
    use std::os::unix::net::UnixListener;

    let directory = tempfile::tempdir().unwrap();
    let socket_path = directory.path().join("zmux.sock");
    let listener = UnixListener::bind(&socket_path).unwrap();
    Endpoint {
        version: crate::transport::ENDPOINT_VERSION,
        protocol_version: PROTOCOL_VERSION,
        process_id: 4242,
        socket_path,
        token: "test-token".to_owned(),
    }
    .write(&directory.path().join("zmux.json"))
    .unwrap();

    let server = std::thread::spawn(move || {
        // `connect_endpoint` checks socket liveness first. The readiness probe
        // is the next connection and is the one that must receive a response.
        let _ = listener.accept().unwrap();
        let (stream, _) = listener.accept().unwrap();
        let mut connection = Connection::new(stream);
        let (envelope, _) = connection.receive::<Envelope>().unwrap();
        assert!(matches!(envelope.request, Request::Ping));
        connection.send(&Response::Ok).unwrap();
    });

    assert!(
        Client::connect_ready_at(directory.path())
            .unwrap()
            .is_some()
    );
    server.join().unwrap();
}

#[cfg(unix)]
#[test]
fn ready_connection_rejects_a_failed_ping() {
    use std::os::unix::net::UnixListener;

    let directory = tempfile::tempdir().unwrap();
    let socket_path = directory.path().join("zmux.sock");
    let listener = UnixListener::bind(&socket_path).unwrap();
    Endpoint {
        version: crate::transport::ENDPOINT_VERSION,
        protocol_version: PROTOCOL_VERSION,
        process_id: 4242,
        socket_path,
        token: "test-token".to_owned(),
    }
    .write(&directory.path().join("zmux.json"))
    .unwrap();

    let server = std::thread::spawn(move || {
        let _ = listener.accept().unwrap();
        let (stream, _) = listener.accept().unwrap();
        let mut connection = Connection::new(stream);
        let (envelope, _) = connection.receive::<Envelope>().unwrap();
        assert!(matches!(envelope.request, Request::Ping));
        connection
            .send(&Response::Error {
                message: "not ready".to_owned(),
            })
            .unwrap();
    });

    let error = match Client::connect_ready_at(directory.path()) {
        Err(error) => error,
        Ok(Some(_)) => panic!("a failed ping was accepted"),
        Ok(None) => panic!("the readiness endpoint disappeared"),
    };
    assert!(error.to_string().contains("not ready"), "{error:#}");
    server.join().unwrap();
}

#[cfg(unix)]
#[test]
fn ready_connection_reports_the_daemon_that_answered_its_ping() {
    use std::os::unix::net::UnixListener;

    let directory = tempfile::tempdir().unwrap();
    let socket_path = directory.path().join("zmux.sock");
    let listener = UnixListener::bind(&socket_path).unwrap();
    let endpoint_path = directory.path().join("zmux.json");
    let replaced = Endpoint {
        version: crate::transport::ENDPOINT_VERSION,
        protocol_version: PROTOCOL_VERSION,
        process_id: 4242,
        socket_path: socket_path.clone(),
        token: "kept-token".to_owned(),
    };
    replaced.write(&endpoint_path).unwrap();

    let server = std::thread::spawn({
        let endpoint_path = endpoint_path.clone();
        move || {
            // A Windows replacement binds the socket it inherited the token
            // for while its predecessor's endpoint is still on disk, and
            // publishes its own before it answers anything.
            let _ = listener.accept().unwrap();
            let (stream, _) = listener.accept().unwrap();
            Endpoint {
                process_id: 4243,
                ..replaced
            }
            .write(&endpoint_path)
            .unwrap();
            let mut connection = Connection::new(stream);
            let (envelope, _) = connection.receive::<Envelope>().unwrap();
            assert!(matches!(envelope.request, Request::Ping));
            assert_eq!(envelope.token, "kept-token");
            connection.send(&Response::Ok).unwrap();
        }
    });

    let client = Client::connect_ready_at(directory.path()).unwrap().unwrap();
    assert_eq!(client.process_id(), 4243);
    server.join().unwrap();
}

#[cfg(unix)]
#[test]
fn ready_connection_refreshes_a_stale_endpoint_token() {
    use std::os::unix::net::UnixListener;

    let directory = tempfile::tempdir().unwrap();
    let socket_path = directory.path().join("zmux.sock");
    let listener = UnixListener::bind(&socket_path).unwrap();
    let endpoint_path = directory.path().join("zmux.json");
    let old = Endpoint {
        version: crate::transport::ENDPOINT_VERSION,
        protocol_version: PROTOCOL_VERSION,
        process_id: 4242,
        socket_path: socket_path.clone(),
        token: "old-token".to_owned(),
    };
    old.write(&endpoint_path).unwrap();

    let server = std::thread::spawn({
        let endpoint_path = endpoint_path.clone();
        let socket_path = socket_path.clone();
        move || {
            // The first connection is the liveness check performed while the
            // endpoint is read. The second is the readiness ping, which sees
            // the token from the stale endpoint file.
            let _ = listener.accept().unwrap();
            let (stream, _) = listener.accept().unwrap();
            let mut connection = Connection::new(stream);
            let (envelope, _) = connection.receive::<Envelope>().unwrap();
            assert!(matches!(envelope.request, Request::Ping));
            assert_eq!(envelope.token, "old-token");
            connection
                .send(&Response::Error {
                    message: "invalid multiplexer token".to_owned(),
                })
                .unwrap();

            Endpoint {
                version: crate::transport::ENDPOINT_VERSION,
                protocol_version: PROTOCOL_VERSION,
                process_id: 4243,
                socket_path,
                token: "new-token".to_owned(),
            }
            .write(&endpoint_path)
            .unwrap();

            let (stream, _) = listener.accept().unwrap();
            let mut connection = Connection::new(stream);
            let (envelope, _) = connection.receive::<Envelope>().unwrap();
            assert!(matches!(envelope.request, Request::Ping));
            assert_eq!(envelope.token, "new-token");
            connection.send(&Response::Ok).unwrap();
        }
    });

    let client = Client::connect_ready_at(directory.path()).unwrap().unwrap();
    assert_eq!(client.process_id(), 4243);
    server.join().unwrap();
}

#[cfg(unix)]
#[test]
fn readiness_refreshes_a_changed_endpoint_after_transport_failure() {
    use std::os::unix::net::UnixListener;

    let directory = tempfile::tempdir().unwrap();
    let endpoint_path = directory.path().join("zmux.json");
    let old_socket_path = directory.path().join("old-zmux.sock");
    let new_socket_path = directory.path().join("new-zmux.sock");
    let listener = UnixListener::bind(&old_socket_path).unwrap();
    Endpoint {
        version: crate::transport::ENDPOINT_VERSION,
        protocol_version: PROTOCOL_VERSION,
        process_id: 4242,
        socket_path: old_socket_path,
        token: "old-token".to_owned(),
    }
    .write(&endpoint_path)
    .unwrap();

    let server = std::thread::spawn({
        let endpoint_path = endpoint_path.clone();
        let new_socket_path = new_socket_path.clone();
        move || {
            // The first connection is the liveness check performed while the
            // client reads the initial endpoint. The second is its readiness
            // ping, which establishes the client with the old endpoint.
            let _ = listener.accept().unwrap();
            let (stream, _) = listener.accept().unwrap();
            let mut connection = Connection::new(stream);
            let (envelope, _) = connection.receive::<Envelope>().unwrap();
            assert!(matches!(envelope.request, Request::Ping));
            connection.send(&Response::Ok).unwrap();

            // Simulate a daemon restart that publishes a different socket.
            // The client still has the old endpoint cached when this listener
            // disappears, so the next readiness check must reread the file.
            drop(listener);
            let new_listener = UnixListener::bind(&new_socket_path).unwrap();
            Endpoint {
                version: crate::transport::ENDPOINT_VERSION,
                protocol_version: PROTOCOL_VERSION,
                process_id: 4243,
                socket_path: new_socket_path,
                token: "new-token".to_owned(),
            }
            .write(&endpoint_path)
            .unwrap();

            let (stream, _) = new_listener.accept().unwrap();
            let mut connection = Connection::new(stream);
            let (envelope, _) = connection.receive::<Envelope>().unwrap();
            assert!(matches!(envelope.request, Request::Ping));
            assert_eq!(envelope.token, "new-token");
            connection.send(&Response::Ok).unwrap();
        }
    });

    let client = Client::connect_ready_at(directory.path()).unwrap().unwrap();
    client
        .ping_until_ready(Instant::now() + Duration::from_secs(1))
        .unwrap();
    assert_eq!(client.process_id(), 4243);
    server.join().unwrap();
}

#[cfg(unix)]
#[test]
fn configure_retries_after_a_pre_dispatch_stale_endpoint_token() {
    use std::os::unix::net::UnixListener;

    let directory = tempfile::tempdir().unwrap();
    let socket_path = directory.path().join("zmux.sock");
    let listener = UnixListener::bind(&socket_path).unwrap();
    let endpoint_path = directory.path().join("zmux.json");
    let old = Endpoint {
        version: crate::transport::ENDPOINT_VERSION,
        protocol_version: PROTOCOL_VERSION,
        process_id: 4242,
        socket_path: socket_path.clone(),
        token: "old-token".to_owned(),
    };
    old.write(&endpoint_path).unwrap();

    let server = std::thread::spawn({
        let endpoint_path = endpoint_path.clone();
        let socket_path = socket_path.clone();
        move || {
            // The first connection is the liveness probe from
            // `connect_existing_at`.
            let _ = listener.accept().unwrap();

            // `configure_raw` settles readiness before sending the request.
            let (stream, _) = listener.accept().unwrap();
            let mut connection = Connection::new(stream);
            let (envelope, _) = connection.receive::<Envelope>().unwrap();
            assert!(matches!(envelope.request, Request::Ping));
            assert_eq!(envelope.token, "old-token");
            connection.send(&Response::Ok).unwrap();

            let (stream, _) = listener.accept().unwrap();
            let mut connection = Connection::new(stream);
            let (envelope, _) = connection.receive::<Envelope>().unwrap();
            assert!(matches!(envelope.request, Request::Configure { .. }));
            assert_eq!(envelope.token, "old-token");
            connection
                .send(&Response::Error {
                    message: "invalid multiplexer token".to_owned(),
                })
                .unwrap();

            Endpoint {
                version: crate::transport::ENDPOINT_VERSION,
                protocol_version: PROTOCOL_VERSION,
                process_id: 4243,
                socket_path,
                token: "new-token".to_owned(),
            }
            .write(&endpoint_path)
            .unwrap();

            let (stream, _) = listener.accept().unwrap();
            let mut connection = Connection::new(stream);
            let (envelope, _) = connection.receive::<Envelope>().unwrap();
            assert!(matches!(envelope.request, Request::Ping));
            assert_eq!(envelope.token, "new-token");
            connection.send(&Response::Ok).unwrap();

            let (stream, _) = listener.accept().unwrap();
            let mut connection = Connection::new(stream);
            let (envelope, _) = connection.receive::<Envelope>().unwrap();
            assert!(matches!(envelope.request, Request::Configure { .. }));
            assert_eq!(envelope.token, "new-token");
            connection.send(&Response::Ok).unwrap();
        }
    });

    let client = Client::connect_existing_at(directory.path())
        .unwrap()
        .unwrap();
    client
        .configure(Retention::Memory { bytes: 4096 }, Vec::new())
        .unwrap();
    assert_eq!(client.process_id(), 4243);
    server.join().unwrap();
}

#[cfg(feature = "session-persistence")]
#[test]
fn temporary_recipient_failure_degrades_disk_to_memory_without_recipients() {
    let fallback = Retention::Memory { bytes: 16_384 };
    let (effective, reason, recipients) = resolve_effective_retention(
        Retention::Disk,
        &["github:zetta-user".to_owned()],
        fallback,
        |_| {
            Err(crate::persistence::RecipientResolutionError::Temporary(
                anyhow::anyhow!("GitHub DNS lookup failed"),
            ))
        },
    )
    .unwrap();

    assert_eq!(effective, fallback);
    assert!(reason.unwrap().contains("GitHub DNS lookup failed"));
    assert!(recipients.is_empty());
}

#[cfg(feature = "session-persistence")]
#[test]
fn permanent_recipient_failure_does_not_degrade_disk_to_memory() {
    let error = resolve_effective_retention(
        Retention::Disk,
        &["github:zetta-user".to_owned()],
        Retention::Memory { bytes: 16_384 },
        |_| {
            Err(crate::persistence::RecipientResolutionError::Permanent(
                anyhow::anyhow!("invalid GitHub SSH key"),
            ))
        },
    )
    .unwrap_err();

    assert!(error.to_string().contains("invalid GitHub SSH key"));
}

#[test]
fn the_multiplexer_is_resolved_beside_this_executable_not_from_the_path() {
    // Resolving through PATH would let an unrelated `zmux` earlier in it be
    // handed a session's terminals.
    let (executable, arguments) = multiplexer_command().unwrap();

    assert!(
        executable.is_absolute(),
        "{} must not depend on PATH lookup",
        executable.display()
    );
    assert!(arguments.contains(&"--daemon".to_owned()));
    // Running as the test binary, there is no `zmux` beside it, so the
    // fallback routes through this executable's own subcommand.
    let name = executable
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    let is_zmux = name == "zmux" || (cfg!(windows) && name.eq_ignore_ascii_case("zmux.exe"));
    if !is_zmux {
        assert_eq!(arguments.first().map(String::as_str), Some("mux"));
    }
}

#[test]
fn only_an_unknown_configure_variant_triggers_the_upgrade_fallback() {
    for message in [
        "unknown variant `configure`, expected `spawn`",
        "unknown variant 'configure', expected 'spawn'",
        "unknown variant \"configure\", expected \"spawn\"",
    ] {
        assert!(
            is_unsupported_configure(&anyhow::anyhow!(message)),
            "{message}"
        );
    }

    for message in [
        "unknown variant `spawn`, expected `configure`",
        "the daemon rejected the configure request",
        "unknown field `configure`",
    ] {
        assert!(
            !is_unsupported_configure(&anyhow::anyhow!(message)),
            "{message}"
        );
    }
}

#[test]
fn a_configured_zetta_daemon_starts_without_a_retention_argument() {
    let mut arguments = vec!["--daemon".to_owned()];
    append_startup_retention_arguments(&mut arguments, None);
    assert_eq!(arguments, ["--daemon"]);
}

#[test]
fn an_independent_daemon_can_still_receive_a_retention_bootstrap() {
    let mut arguments = vec!["--daemon".to_owned()];
    append_startup_retention_arguments(&mut arguments, Some(Retention::Memory { bytes: 4096 }));
    assert_eq!(
        arguments,
        [
            "--daemon",
            "--retention",
            "memory",
            "--retention-bytes",
            "4096"
        ]
    );
}

#[test]
fn an_exit_report_waits_for_a_late_shared_reporter() {
    let reporters = ExitReporters::default();
    let (sender, receiver) = async_channel::unbounded();

    reporters.report(42, Some(1792), false);
    reporters.register_shared(42, sender);

    assert_eq!(
        receiver.recv_blocking().unwrap(),
        PaneExitReport {
            raw_status: Some(1792),
            input_sent: false,
            disconnected: false,
        }
    );
}

#[cfg(unix)]
#[test]
fn a_shared_attachment_preserves_its_advertised_viewport_without_a_size_report() {
    use std::os::unix::net::UnixListener;

    let directory = tempfile::tempdir().unwrap();
    let socket_path = directory.path().join("zmux.sock");
    let listener = UnixListener::bind(&socket_path).unwrap();
    Endpoint {
        version: crate::transport::ENDPOINT_VERSION,
        protocol_version: PROTOCOL_VERSION,
        process_id: 4242,
        socket_path,
        token: "test-token".to_owned(),
    }
    .write(&directory.path().join("zmux.json"))
    .unwrap();

    let server = thread::spawn(move || {
        // `connect_existing_at` probes liveness before returning the client.
        let _ = listener.accept().unwrap();

        let (stream, _) = listener.accept().unwrap();
        let mut connection = Connection::new(stream);
        let (envelope, _) = connection.receive::<Envelope>().unwrap();
        assert!(matches!(envelope.request, Request::Ping));
        connection.send(&Response::Ok).unwrap();

        let (stream, _) = listener.accept().unwrap();
        let mut connection = Connection::new(stream);
        let (envelope, _) = connection.receive::<Envelope>().unwrap();
        assert!(matches!(
            envelope.request,
            Request::Attach(crate::messages::AttachRequest { .. })
        ));
        connection
            .send(&Response::SharedAttached {
                pane_id: 2,
                child_pid: 3,
                replay_length: 0,
                state: serde_json::json!({}),
                summary: Box::new(crate::protocol::BackgroundSessionSummary {
                    id: 1,
                    title: "shared".to_owned(),
                    authentication_required: false,
                    active_pane: 2,
                    layout: crate::protocol::BackgroundPaneLayout::Pane { pane_id: 2 },
                    panes: Vec::new(),
                    held: false,
                    scoped_to: None,
                    key_envelope: None,
                }),
                columns: 80,
                lines: 24,
            })
            .unwrap();
    });

    let client = Client::connect_existing_at(directory.path())
        .unwrap()
        .unwrap();
    let AttachOutcome::SharedAttached { pane, .. } = client.attach(1, Some(2), None).unwrap()
    else {
        panic!("expected shared attachment");
    };
    assert_eq!(pane.take_initial_viewport(), Some((80, 24)));
    assert!(pane.take_revisioned_sizes().is_empty());
    server.join().unwrap();
}

#[cfg(unix)]
#[test]
fn a_shared_reader_keeps_coalesced_replay_events_and_full_duplex_input() {
    use std::io::{Read as _, Write as _};

    let (mut server_stream, client_stream) = Stream::pair().unwrap();
    let replay = b"replay";
    let output = b"live-output";
    let response = Response::SharedAttached {
        pane_id: 2,
        child_pid: 3,
        replay_length: replay.len(),
        state: serde_json::json!({}),
        summary: Box::new(crate::protocol::BackgroundSessionSummary {
            id: 1,
            title: "shared".to_owned(),
            authentication_required: false,
            active_pane: 2,
            layout: crate::protocol::BackgroundPaneLayout::Pane { pane_id: 2 },
            panes: Vec::new(),
            held: false,
            scoped_to: None,
            key_envelope: None,
        }),
        columns: 80,
        lines: 24,
    };
    let size = Event::Size {
        session_id: 1,
        pane_id: 2,
        revision: SessionRevision::INITIAL,
        columns: 72,
        lines: 20,
    };
    let output_event = Event::Output {
        pane_id: 2,
        length: output.len(),
    };
    let mut wire = crate::transport::encode_message(&response).unwrap();
    wire.extend_from_slice(replay);
    wire.extend_from_slice(&crate::transport::encode_message(&size).unwrap());
    wire.extend_from_slice(&crate::transport::encode_message(&output_event).unwrap());
    wire.extend_from_slice(output);
    server_stream.write_all(&wire).unwrap();

    let mut connection = Connection::new(client_stream);
    let (received, _) = connection.receive::<Response>().unwrap();
    let Response::SharedAttached {
        pane_id,
        child_pid,
        columns,
        lines,
        ..
    } = received
    else {
        panic!("expected shared attachment");
    };
    assert_eq!(connection.read_exact(replay.len()).unwrap(), replay);

    let shared = SharedPane::from_connection(
        1,
        pane_id,
        child_pid,
        connection,
        replay.to_vec(),
        Some((columns, lines)),
    );
    // The dimensions in SharedAttached are an initial display viewport, not a
    // size report from this new viewer.
    assert_eq!(shared.take_initial_viewport(), Some((80, 24)));
    assert!(shared.take_revisioned_sizes().is_empty());
    let mut reader = shared.reader();
    let mut byte = [0; 1];
    assert_eq!(
        reader.read(&mut byte).unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    assert_eq!(shared.take_sizes(), vec![(72, 20)]);
    // A size frame is a stream boundary: the htop/vim redraw queued after it
    // must wait until the terminal has switched grids.
    shared.finish_size_application((SessionRevision::INITIAL, 72, 20));
    let mut received_output = vec![0; output.len()];
    reader.read_exact(&mut received_output).unwrap();
    assert_eq!(received_output, output);

    shared.send_input(b"typed").unwrap();
    let mut server_connection = Connection::new(server_stream);
    let (request, _) = server_connection.receive::<Request>().unwrap();
    assert!(matches!(request, Request::Input { length: 5 }));
    assert_eq!(server_connection.read_exact(5).unwrap(), b"typed");
}

#[cfg(unix)]
#[test]
fn an_idle_shared_reader_does_not_delay_input_writes() {
    use std::io::Read as _;

    let (server_stream, client_stream) = Stream::pair().unwrap();
    let shared =
        SharedPane::from_connection(1, 2, 3, Connection::new(client_stream), Vec::new(), None);
    let mut reader = shared.reader();
    let reader_thread = thread::spawn(move || {
        let mut byte = [0; 1];
        let started = Instant::now();
        let result = reader.read(&mut byte);
        (started.elapsed(), result)
    });

    // Give the reader time to enter its idle receive. The old implementation
    // held the writer mutex for the whole 500 ms timeout here.
    thread::sleep(Duration::from_millis(50));
    let started = Instant::now();
    shared.send_input(b"typed").unwrap();
    assert!(
        started.elapsed() < SHARED_READ_TIMEOUT / 2,
        "input was delayed by the idle reader: {:?}",
        started.elapsed()
    );
    shared.send_resize(80, 24).unwrap();

    let mut server = Connection::new(server_stream);
    let (request, _) = server.receive::<Request>().unwrap();
    assert!(matches!(request, Request::Input { length: 5 }));
    assert_eq!(server.read_exact(5).unwrap(), b"typed");
    let (request, _) = server.receive::<Request>().unwrap();
    assert!(matches!(
        request,
        Request::Resize {
            session_id: 1,
            pane_id: 2,
            revision: Some(SessionRevision::INITIAL),
            columns: 80,
            lines: 24,
        }
    ));
    drop(server);

    let (_, result) = reader_thread.join().unwrap();
    assert!(result.is_err());
}

#[cfg(unix)]
#[test]
fn a_shared_reader_replays_a_replacement_before_framed_events_without_duplication() {
    use std::io::{Read as _, Write as _};

    let (initial_server, initial_client) = Stream::pair().unwrap();
    let shared = SharedPane::from_connection(
        1,
        2,
        3,
        Connection::new(initial_client),
        Vec::new(),
        Some((80, 24)),
    );
    assert_eq!(shared.take_initial_viewport(), Some((80, 24)));
    let mut reader = shared.reader();
    drop(initial_server);

    let (mut replacement_server, replacement_client) = Stream::pair().unwrap();
    let replacement = SharedPane::from_connection(
        1,
        2,
        3,
        Connection::new(replacement_client),
        b"reconnected".to_vec(),
        Some((70, 20)),
    );
    replacement
        .sizes
        .lock()
        .recover_poison()
        .push((SessionRevision::INITIAL, 70, 20));
    shared.replace_connection_from(&replacement).unwrap();
    // A reconnection is another attach stream, so its advertised viewport is
    // carried through even after the failed stream's viewport was consumed.
    assert_eq!(shared.take_initial_viewport(), Some((70, 20)));

    let output = b"new-output";
    let mut wire = crate::transport::encode_message(&Event::Size {
        session_id: 1,
        pane_id: 2,
        revision: SessionRevision::INITIAL,
        columns: 72,
        lines: 22,
    })
    .unwrap();
    wire.extend_from_slice(
        &crate::transport::encode_message(&Event::Output {
            pane_id: 2,
            length: output.len(),
        })
        .unwrap(),
    );
    wire.extend_from_slice(output);
    replacement_server.write_all(&wire).unwrap();

    let mut replay_bytes = vec![0; b"reconnected".len()];
    reader.read_exact(&mut replay_bytes).unwrap();
    assert_eq!(replay_bytes, b"reconnected");
    let mut byte = [0; 1];
    assert_eq!(
        reader.read(&mut byte).unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    assert_eq!(shared.take_sizes(), vec![(70, 20), (72, 22)]);
    shared.finish_size_application((SessionRevision::INITIAL, 72, 22));
    let mut output_bytes = vec![0; output.len()];
    reader.read_exact(&mut output_bytes).unwrap();
    assert_eq!(output_bytes, output);

    // The writer follows the same replacement as the reader. Input queued by
    // the terminal while the old relay was down must reach the new socket.
    shared.send_input(b"after-reconnect").unwrap();
    let mut replacement_connection = Connection::new(replacement_server);
    let (request, _) = replacement_connection.receive::<Request>().unwrap();
    assert!(matches!(request, Request::Input { length: 15 }));
    assert_eq!(
        replacement_connection.read_exact(15).unwrap(),
        b"after-reconnect"
    );
}

/// The stall this pins: the daemon retired a viewer's relay, which ends with
/// `SharedClosed`, and the window reattached. The reader took `SharedClosed`
/// as the end of the pane — its thread exited — while the replacement sat in
/// the handoff queue with nothing left to read it, and the pane froze.
#[cfg(unix)]
#[test]
fn a_shared_reader_moves_to_a_queued_replacement_instead_of_ending_on_shared_closed() {
    use std::io::{Read as _, Write as _};

    let (mut initial_server, initial_client) = Stream::pair().unwrap();
    let shared =
        SharedPane::from_connection(1, 2, 3, Connection::new(initial_client), Vec::new(), None);
    let mut reader = shared.reader();

    let (mut replacement_server, replacement_client) = Stream::pair().unwrap();
    let replacement = SharedPane::from_connection(
        1,
        2,
        3,
        Connection::new(replacement_client),
        b"replayed".to_vec(),
        None,
    );
    shared.replace_connection_from(&replacement).unwrap();

    let before = b"before";
    let mut wire = crate::transport::encode_message(&Event::Output {
        pane_id: 2,
        length: before.len(),
    })
    .unwrap();
    wire.extend_from_slice(before);
    wire.extend_from_slice(
        &crate::transport::encode_message(&Event::SharedClosed {
            session_id: 1,
            pane_id: 2,
        })
        .unwrap(),
    );
    initial_server.write_all(&wire).unwrap();
    drop(initial_server);
    let live = b"live";
    let mut wire = crate::transport::encode_message(&Event::Output {
        pane_id: 2,
        length: live.len(),
    })
    .unwrap();
    wire.extend_from_slice(live);
    replacement_server.write_all(&wire).unwrap();

    let mut received = vec![0; before.len() + b"replayed".len() + live.len()];
    reader.read_exact(&mut received).unwrap();
    assert_eq!(received, b"beforereplayedlive");
}

/// The stall this pins: a daemon replacing itself closes every relay, and the
/// replacement has no serve loop left to report the failure from. A window
/// that waited for that report kept a pane frozen on a dead connection, so the
/// reader has to say itself — once per loss, however often it retries.
#[cfg(unix)]
#[test]
fn a_shared_reader_signals_a_lost_stream_once_until_a_replacement_is_installed() {
    use std::io::Read as _;

    let (initial_server, initial_client) = Stream::pair().unwrap();
    let shared =
        SharedPane::from_connection(1, 2, 3, Connection::new(initial_client), Vec::new(), None);
    let lost = shared.stream_lost_signal();
    let mut reader = shared.reader();
    drop(initial_server);

    let mut byte = [0; 1];
    assert_eq!(
        reader.read(&mut byte).unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    assert!(shared.stream_lost());
    assert!(lost.try_recv().is_ok());
    // Drained in between, so a signal per retry would show up here rather
    // than collapse into the one already pending.
    for _ in 0..2 {
        assert_eq!(
            reader.read(&mut byte).unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    }
    assert!(lost.try_recv().is_err(), "one loss is one signal");

    let (replacement_server, replacement_client) = Stream::pair().unwrap();
    let replacement = SharedPane::from_connection(
        1,
        2,
        3,
        Connection::new(replacement_client),
        b"x".to_vec(),
        None,
    );
    shared.replace_connection_from(&replacement).unwrap();
    assert!(shared.replacement_pending());
    reader.read_exact(&mut byte).unwrap();
    assert!(!shared.replacement_pending());
    assert!(!shared.stream_lost());

    // The replacement breaking is a new loss, and is signalled again.
    drop(replacement_server);
    assert_eq!(
        reader.read(&mut byte).unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    assert!(lost.try_recv().is_ok());
}

/// A holder that applies no grid can let go of a size frame it never matched,
/// and the stream then carries on with what was queued behind it.
#[cfg(unix)]
#[test]
fn a_held_size_frame_can_be_released_without_a_match() {
    use std::io::{Read as _, Write as _};

    let (mut server, client) = Stream::pair().unwrap();
    let shared = SharedPane::from_connection(1, 2, 3, Connection::new(client), Vec::new(), None);
    let mut reader = shared.reader();
    let output = b"after";
    let mut wire = crate::transport::encode_message(&Event::Size {
        session_id: 1,
        pane_id: 2,
        revision: SessionRevision(4),
        columns: 90,
        lines: 30,
    })
    .unwrap();
    wire.extend_from_slice(
        &crate::transport::encode_message(&Event::Output {
            pane_id: 2,
            length: output.len(),
        })
        .unwrap(),
    );
    wire.extend_from_slice(output);
    server.write_all(&wire).unwrap();

    let mut byte = [0; 1];
    assert_eq!(
        reader.read(&mut byte).unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    // Held: a release for some other frame does not let go of it.
    shared.finish_size_application((SessionRevision(3), 90, 30));
    assert_eq!(
        reader.read(&mut byte).unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    assert_eq!(
        shared.release_size_hold(),
        Some((SessionRevision(4), 90, 30))
    );
    assert_eq!(shared.release_size_hold(), None);
    let mut received = vec![0; output.len()];
    reader.read_exact(&mut received).unwrap();
    assert_eq!(received, output);
}

/// With no replacement waiting, `SharedClosed` is still the clean end of the
/// stream a handed-back pane is drained by.
#[cfg(unix)]
#[test]
fn a_shared_reader_ends_on_shared_closed_when_nothing_replaces_it() {
    use std::io::{Read as _, Write as _};

    let (mut server, client) = Stream::pair().unwrap();
    let shared = SharedPane::from_connection(1, 2, 3, Connection::new(client), Vec::new(), None);
    let mut reader = shared.reader();
    server
        .write_all(
            &crate::transport::encode_message(&Event::SharedClosed {
                session_id: 1,
                pane_id: 2,
            })
            .unwrap(),
        )
        .unwrap();
    let mut byte = [0; 1];
    assert_eq!(reader.read(&mut byte).unwrap(), 0);
}

/// A daemon left over from an earlier build has to be reported as one, before
/// anything is sent to it.
///
/// Without this the mismatch surfaces wherever the two builds' messages first
/// disagree: changing `SharedPaneDraft` to name a profile made an older daemon
/// answer "unknown field `profile`" to every attempt to open a pane, because
/// its request never parsed far enough for the version to be compared. The
/// endpoint publishes the version for exactly this reason — so the check
/// happens before a request is framed, not inside one.
#[cfg(unix)]
#[test]
fn a_daemon_from_an_earlier_protocol_is_refused_by_version_not_by_parse_failure() {
    use std::os::unix::net::UnixListener;

    let directory = tempfile::tempdir().unwrap();
    let socket_path = directory.path().join("zmux.sock");
    let _listener = UnixListener::bind(&socket_path).unwrap();
    Endpoint {
        version: crate::transport::ENDPOINT_VERSION,
        protocol_version: PROTOCOL_VERSION - 1,
        process_id: 4242,
        socket_path,
        token: "test-token".to_owned(),
    }
    .write(&directory.path().join("zmux.json"))
    .unwrap();

    let Err(error) = Client::connect_existing_at(directory.path()) else {
        panic!("a daemon speaking another protocol cannot serve this client");
    };
    let error = format!("{error:#}");

    assert!(
        error.contains(&format!("protocol version {}", PROTOCOL_VERSION - 1)),
        "the error has to name the version actually running: {error}"
    );
    assert!(
        error.contains("--upgrade"),
        "and say how to replace it without losing its sessions: {error}"
    );
}

/// A multiplexer that answers and refuses this build's protocol is not a lost
/// multiplexer, and the subscription must not treat it as one.
///
/// `make install` replaces the daemon in place, so a window that was already
/// open finds itself refused for good the moment the new build bumped the
/// protocol. Spending the resubscribe grace on it and then reporting every pane
/// disconnected ended terminals that were working: the descriptors are held
/// here, so nothing about them had stopped working — only the exit status they
/// can eventually be told about is lost.
#[cfg(unix)]
#[test]
fn a_multiplexer_that_refuses_this_protocol_stops_the_subscription_without_ending_the_panes() {
    use std::os::unix::net::UnixListener;

    let directory = tempfile::tempdir().unwrap();
    let socket_path = directory.path().join("zmux.sock");
    let listener = UnixListener::bind(&socket_path).unwrap();
    Endpoint {
        version: crate::transport::ENDPOINT_VERSION,
        protocol_version: PROTOCOL_VERSION,
        process_id: 4242,
        socket_path,
        token: "test-token".to_owned(),
    }
    .write(&directory.path().join("zmux.json"))
    .unwrap();

    // Answers everything until the event stream has been established once, and
    // is a replacement speaking another protocol from then on — which is what
    // an upgrade across a protocol bump leaves an open window talking to.
    let server = std::thread::spawn(move || {
        let mut replaced = false;
        for stream in listener.incoming().flatten() {
            let mut connection = Connection::new(stream);
            let Ok((envelope, _)) = connection.receive::<Envelope>() else {
                // The liveness probe, which sends nothing.
                continue;
            };
            if replaced {
                connection
                    .send(&Response::Error {
                        message: crate::messages::protocol_mismatch_message(
                            PROTOCOL_VERSION + 1,
                            envelope.version,
                        ),
                    })
                    .unwrap();
                return;
            }
            connection.send(&Response::Ok).unwrap();
            if matches!(envelope.request, Request::Subscribe) {
                // The exec. Dropping this connection ends the event stream, and
                // the next request reaches the replacement.
                replaced = true;
            }
        }
    });

    let client = Client::connect_ready_at(directory.path()).unwrap().unwrap();
    let subscription = client.subscribe().unwrap();
    let (exits, pane_exits) = async_channel::unbounded();
    subscription.exits.register_shared(7, exits);

    let deadline = Instant::now() + Duration::from_secs(10);
    while !subscription.superseded.is_superseded() {
        assert!(
            Instant::now() < deadline,
            "the subscription never noticed it had been refused; \
             it is waiting out the {RESUBSCRIBE_GRACE:?} grace instead"
        );
        thread::sleep(Duration::from_millis(20));
    }

    // The pane keeps its reporter: nothing has been said about its process, and
    // nothing should be.
    assert_eq!(subscription.exits.registered(), vec![7]);
    assert!(
        pane_exits.try_recv().is_err(),
        "a refused protocol was reported to the pane as its terminal ending"
    );
    assert!(!pane_exits.is_closed());
    server.join().unwrap();
}
