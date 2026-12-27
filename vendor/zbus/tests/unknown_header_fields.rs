//! A message whose header has fields or flags that zbus doesn't know is read without them
//! (RUSTSEC-2026-0724).

use zbus::{
    Message,
    message::Flags,
    zvariant::{Endian, serialized::Context, serialized::Data},
};

/// A method call to `/` of member `Ping`, with `flags`, and with `field` as the bytes of a field
/// between the path and the member.
fn message(endian: Endian, flags: u8, field: &[u8]) -> zbus::Result<Message> {
    let u32 = |n: u32| match endian {
        Endian::Little => n.to_le_bytes(),
        Endian::Big => n.to_be_bytes(),
    };
    let mut fields = vec![1, 1, b'o', 0];
    fields.extend(u32(1));
    fields.extend(b"/\0");
    fields.resize(16, 0);
    fields.extend(field);
    fields.resize(fields.len().next_multiple_of(8), 0);
    fields.extend([3, 1, b's', 0]);
    fields.extend(u32(4));
    fields.extend(b"Ping\0");

    let order = match endian {
        Endian::Little => b'l',
        Endian::Big => b'B',
    };
    let mut bytes = vec![order, 1, flags, 1];
    bytes.extend(u32(0));
    bytes.extend(u32(7));
    bytes.extend(u32(fields.len() as u32));
    bytes.extend(fields);
    bytes.resize(bytes.len().next_multiple_of(8), 0);

    // SAFETY: These are only read as a header, which is checked.
    unsafe { Message::from_bytes(Data::new(bytes, Context::new_dbus(endian, 0))) }
}

#[test]
fn unknown_fields_are_ignored() {
    for field in [
        &[10, 1, b's', 0, 1, 0, 0, 0, b'a', 0][..],
        &[10, 1, b'u', 0, 7, 0, 0, 0],
        &[0xff, 1, b'y', 0, 7],
        &[10, 1, b'g', 0, 1, b'u', 0],
        &[10, 1, b'v', 0, 1, b'y', 0, 7],
        // A `t`, which takes padding, and structures.
        &[10, 1, b't', 0, 0, 0, 0, 0, 7, 0, 0, 0, 0, 0, 0, 0],
        &[10, 4, b'(', b'y', b'u', b')', 0, 0, 7, 0, 0, 0, 7, 0, 0, 0],
        // Arrays, one of them empty but with padding after its length, and a dictionary.
        &[10, 2, b'a', b'y', 0, 0, 0, 0, 2, 0, 0, 0, 7, 8],
        &[10, 2, b'a', b't', 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        &[
            10, 5, b'a', b'{', b'y', b'y', b'}', 0, 2, 0, 0, 0, 0, 0, 0, 0, 1, 2,
        ],
    ] {
        let msg = message(Endian::Little, 0, field).unwrap_or_else(|e| panic!("{field:?}: {e}"));
        let header = msg.header();
        assert_eq!(header.path().unwrap(), "/", "{field:?}");
        assert_eq!(header.member().unwrap(), "Ping", "{field:?}");

        // Through serde.
        let (header, _): (zbus::message::Header<'_>, _) = msg.data().deserialize().unwrap();
        assert_eq!(header.path().unwrap(), "/", "{field:?}");
        assert_eq!(header.member().unwrap(), "Ping", "{field:?}");
    }

    let msg = message(Endian::Big, 0, &[10, 1, b's', 0, 0, 0, 0, 1, b'a', 0]).unwrap();
    assert_eq!(msg.header().member().unwrap(), "Ping");
}

/// The file descriptor of a handle isn't looked up.
#[cfg(unix)]
#[test]
fn unknown_field_with_a_handle() {
    let msg = message(Endian::Little, 0, &[10, 1, b'h', 0, 7, 0, 0, 0]).unwrap();
    assert_eq!(msg.header().member().unwrap(), "Ping");
}

#[test]
fn invalid_fields_are_errors() {
    for field in [
        // Code 0.
        &[0, 1, b's', 0, 1, 0, 0, 0, b'a', 0][..],
        // A known field of the wrong type.
        &[2, 1, b'u', 0, 7, 0, 0, 0],
        // No type, an invalid one, and values that run past the end.
        &[10, 0, 0],
        &[10, 1, b'(', 0],
        &[10, 1, b's', 0, 0xff, 0xff, 0xff, 0xff],
        &[10, 2, b'a', b'y', 0, 0, 0, 0, 0xff, 0, 0, 0],
    ] {
        assert!(message(Endian::Little, 0, field).is_err(), "{field:?}");
    }

    // Variants in each other, too deep.
    let nested = |n| {
        let mut field = vec![10];
        field.extend([1, b'v', 0].repeat(n));
        field.extend([1, b'y', 0, 7]);
        message(Endian::Little, 0, &field)
    };
    assert!(nested(61).is_ok());
    assert!(nested(62).is_err());
}

#[test]
fn unknown_flags_are_ignored() {
    let msg = message(Endian::Little, 0x81, &[10, 1, b'y', 0, 7]).unwrap();
    assert_eq!(msg.primary_header().flags(), Flags::NoReplyExpected);
}

/// The connection that such a message comes in on goes on working.
#[cfg(all(unix, feature = "p2p", feature = "async-io", not(feature = "tokio")))]
#[test]
fn connection_survives() {
    use futures_util::{StreamExt, try_join};
    use std::os::unix::net::UnixStream;
    use zbus::{Guid, MessageStream, block_on, connection::Builder};

    block_on(async {
        let (a, b) = UnixStream::pair().unwrap();
        let guid = Guid::generate();
        let (server, client) = try_join!(
            Builder::async_io_unix_stream(a)
                .server(guid)
                .unwrap()
                .p2p()
                .build(),
            Builder::async_io_unix_stream(b).p2p().build(),
        )
        .unwrap();
        let mut stream = MessageStream::from(&server);

        for (flags, field) in [
            (0, &[10, 1, b's', 0, 1, 0, 0, 0, b'a', 0][..]),
            (0, &[10, 1, b'h', 0, 7, 0, 0, 0]),
            (0x80, &[]),
            (0, &[]),
        ] {
            let msg = message(Endian::Little, flags, field).unwrap();
            client.send(&msg).await.unwrap();
            let received = stream.next().await.unwrap().unwrap();
            assert_eq!(received.header().member().unwrap(), "Ping");
        }
    });
}
