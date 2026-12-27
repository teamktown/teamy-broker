use super::*;
use crate::platform::pipe_client;
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::UnixListener as StdListener;
use std::process;
use tokio::io::AsyncReadExt;
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

fn endpoint() -> String {
    identity::isolated_endpoint(&format!("teamy-broker-test-{}", Uuid::new_v4())).unwrap()
}

fn remove_lock(endpoint: &str) {
    fs::remove_file(Path::new(endpoint).with_added_extension("lock")).unwrap();
}

#[tokio::test]
async fn first_instance_is_exclusive_and_the_socket_disappears_with_the_last_one() {
    let endpoint = endpoint();
    let _ = create(&endpoint, false).unwrap_err();
    let first = create(&endpoint, true).unwrap();
    assert_eq!(
        create(&endpoint, true).unwrap_err().to_string(),
        "endpoint already in use"
    );
    let second = create(&endpoint, false).unwrap();
    drop(first);
    assert!(Path::new(&endpoint).exists());
    let _ = create(&endpoint, true).unwrap_err();
    drop(second);
    assert!(!Path::new(&endpoint).exists());
    let absent = pipe_client::open(&endpoint).await.unwrap_err();
    assert!(pipe_client::is_absent(&absent));
    drop(create(&endpoint, true).unwrap());
    remove_lock(&endpoint);
}

#[tokio::test]
async fn only_this_user_can_reach_the_socket_and_the_kernel_identifies_the_client() {
    let endpoint = endpoint();
    let mut server = create(&endpoint, true).unwrap();
    let _ = client_process_id(&server).unwrap_err();
    assert_eq!(
        server.read_u8().await.unwrap_err().kind(),
        io::ErrorKind::NotConnected
    );
    let socket = fs::symlink_metadata(&endpoint).unwrap();
    assert_eq!(socket.mode() & 0o777, 0o600);
    let directory = fs::symlink_metadata(Path::new(&endpoint).parent().unwrap()).unwrap();
    assert_eq!(directory.mode() & 0o777, 0o700);

    let mut client = pipe_client::open(&endpoint).await.unwrap();
    server.connect().await.unwrap();
    assert_eq!(client_process_id(&server).unwrap(), process::id());
    client.write_u8(7).await.unwrap();
    assert_eq!(server.read_u8().await.unwrap(), 7);
    drop(client);
    assert_eq!(
        server.read_u8().await.unwrap_err().kind(),
        io::ErrorKind::UnexpectedEof
    );
    drop(server);
    remove_lock(&endpoint);
}

#[tokio::test]
async fn a_socket_left_by_a_killed_broker_is_absent_to_clients_and_replaced_on_start() {
    let endpoint = endpoint();
    drop(create(&endpoint, true).unwrap());
    drop(StdListener::bind(&endpoint).unwrap());
    assert!(Path::new(&endpoint).exists());
    let refused = pipe_client::open(&endpoint).await.unwrap_err();
    assert!(pipe_client::is_absent(&refused));
    let server = create(&endpoint, true).unwrap();
    drop(pipe_client::open(&endpoint).await.unwrap());
    drop(server);
    remove_lock(&endpoint);
}

#[tokio::test]
async fn a_directory_that_others_can_enter_is_rejected() {
    let endpoint = endpoint();
    let shared = Path::new(&endpoint)
        .parent()
        .unwrap()
        .join(format!("shared-{}", Uuid::new_v4()));
    fs::create_dir(&shared).unwrap();
    fs::set_permissions(&shared, Permissions::from_mode(0o755)).unwrap();
    let inside = shared.join("socket");
    let error = create(inside.to_str().unwrap(), true).unwrap_err();
    assert_eq!(error.to_string(), "private runtime directory unavailable");
    assert!(!inside.exists());
    fs::remove_dir(shared).unwrap();
}
