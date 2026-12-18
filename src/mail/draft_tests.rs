use base64::Engine;

use super::address::split_addresses;
use super::draft::{build_draft_raw_message, DraftAttachment};
use super::{DraftMessage, RepliedMessage};

const OWN: &str = "me@example.com";

fn replied(from: &str, to: &str, cc: Option<&str>) -> RepliedMessage {
    RepliedMessage {
        thread_id: "thread-123".into(),
        message_id_header: Some("<original@example.com>".into()),
        references: None,
        subject: "Plan".into(),
        from: Some(from.into()),
        reply_to: None,
        to: Some(to.into()),
        cc: cc.map(str::to_string),
    }
}

#[test]
fn split_addresses_keeps_commas_inside_quoted_names() {
    assert_eq!(
        split_addresses("\"Doe, Jane\" <jane@example.com>, bob@example.com,  "),
        ["\"Doe, Jane\" <jane@example.com>", "bob@example.com"]
    );
}

#[test]
fn reply_goes_to_the_sender_and_joins_the_thread() {
    let message =
        replied("Alice <alice@example.com>", OWN, None).address_reply(OWN, DraftMessage::default());

    assert_eq!(message.to, ["Alice <alice@example.com>"]);
    assert_eq!(message.subject, "Re: Plan");
    let thread = message.thread.unwrap();
    assert_eq!(thread.thread_id, "thread-123");
    assert_eq!(
        thread.in_reply_to.as_deref(),
        Some("<original@example.com>")
    );
}

#[test]
fn reply_to_own_message_goes_to_its_recipients() {
    let message = replied(
        "Me <me@example.com>",
        "bob@example.com, carol@example.com",
        None,
    )
    .address_reply(OWN, DraftMessage::default());

    assert_eq!(message.to, ["bob@example.com", "carol@example.com"]);
}

#[test]
fn reply_all_copies_other_recipients_without_own_address() {
    let message = replied(
        "Alice <alice@example.com>",
        "Me <ME@example.com>, bob@example.com",
        Some("carol@example.com, alice@example.com"),
    )
    .address_reply_all(OWN, DraftMessage::default());

    assert_eq!(message.to, ["Alice <alice@example.com>"]);
    assert_eq!(message.cc, ["bob@example.com", "carol@example.com"]);
}

#[test]
fn reply_all_to_own_message_keeps_its_to_and_cc() {
    let message = replied(
        OWN,
        "bob@example.com",
        Some("carol@example.com, me@example.com"),
    )
    .address_reply_all(
        OWN,
        DraftMessage {
            cc: vec!["dave@example.com".into()],
            ..DraftMessage::default()
        },
    );

    assert_eq!(message.to, ["bob@example.com"]);
    assert_eq!(message.cc, ["carol@example.com", "dave@example.com"]);
}

#[test]
fn reply_all_to_a_note_to_self_replies_to_self() {
    let message = replied(OWN, OWN, None).address_reply_all(OWN, DraftMessage::default());

    assert_eq!(message.to, [OWN]);
    assert!(message.cc.is_empty());
}

fn header_lines(message: &DraftMessage, start_of_header: &str) -> String {
    let raw = build_draft_raw_message(message).unwrap();
    let start = raw.find(start_of_header).unwrap();
    let mut lines = raw[start..].split("\r\n");
    let mut header = lines.next().unwrap().to_string();
    for line in lines.take_while(|line| line.starts_with(' ')) {
        header.push_str("\r\n");
        header.push_str(line);
    }
    header
}

fn decode_encoded_words(header: &str) -> String {
    let bytes: Vec<u8> = header
        .split_whitespace()
        .filter_map(|word| {
            word.strip_prefix("=?utf-8?B?")
                .and_then(|word| word.strip_suffix("?="))
        })
        .flat_map(|data| {
            base64::engine::general_purpose::STANDARD
                .decode(data)
                .unwrap()
        })
        .collect();
    String::from_utf8(bytes).unwrap()
}

#[test]
fn ascii_subject_and_pre_encoded_subject_are_written_unchanged() {
    for subject in ["Quarterly plan", "=?utf-8?b?4LiC4LmJ4Lit4LmA4Liq4LiZ4Lit?="] {
        let message = DraftMessage {
            subject: subject.into(),
            ..DraftMessage::default()
        };

        assert_eq!(
            header_lines(&message, "Subject: "),
            format!("Subject: {subject}")
        );
    }
}

#[test]
fn non_ascii_subject_is_rfc_2047_encoded_and_folded() {
    let subject = "ข้อเสนอโครงการพัฒนาระบบสำหรับลูกค้าองค์กรขนาดใหญ่ Café 😀";
    let message = DraftMessage {
        subject: subject.into(),
        ..DraftMessage::default()
    };

    let header = header_lines(&message, "Subject: ");

    assert!(header.is_ascii());
    assert!(header.contains("\r\n "));
    assert!(header.split("\r\n").all(|line| line.len() <= 78));
    assert_eq!(decode_encoded_words(&header), subject);
}

#[test]
fn non_ascii_display_names_are_encoded_and_addresses_kept() {
    let message = DraftMessage {
        to: vec![
            "ทดสอบ Café <alice@example.com>".into(),
            "\"Doe, Jane\" <jane@example.com>".into(),
        ],
        cc: vec!["\"Zoë\" <zoe@example.com>".into()],
        ..DraftMessage::default()
    };

    let to = header_lines(&message, "To: ");
    let cc = header_lines(&message, "Cc: ");

    assert!(to.is_ascii());
    assert!(to.contains("<alice@example.com>,"));
    assert!(to.contains("\"Doe, Jane\" <jane@example.com>"));
    assert_eq!(
        decode_encoded_words(to.split('<').next().unwrap()),
        "ทดสอบ Café"
    );
    assert_eq!(decode_encoded_words(&cc), "Zoë");
    assert!(cc.ends_with(" <zoe@example.com>"));
}

#[test]
fn non_ascii_attachment_filename_uses_rfc_2231() {
    let message = DraftMessage {
        attachments: vec![DraftAttachment {
            filename: "Résumé ไทย.pdf".into(),
            content_type: "application/pdf".into(),
            data: b"pdf".to_vec(),
            content_id: None,
        }],
        ..DraftMessage::default()
    };

    let disposition = header_lines(&message, "Content-Disposition: ");
    let content_type = header_lines(&message, "Content-Type: application/pdf");

    assert_eq!(
        disposition,
        "Content-Disposition: attachment;\r\n filename*=UTF-8''R%C3%A9sum%C3%A9%20%E0%B9%84%E0%B8%97%E0%B8%A2.pdf"
    );
    assert!(content_type
        .ends_with("\r\n name*=UTF-8''R%C3%A9sum%C3%A9%20%E0%B9%84%E0%B8%97%E0%B8%A2.pdf"));
}

#[test]
fn reply_subject_starting_with_multibyte_characters_gets_re_prefix() {
    let mut original = replied("Alice <alice@example.com>", OWN, None);
    original.subject = "😀 ข้อเสนอ".into();

    let message = original.address_reply(OWN, DraftMessage::default());

    assert_eq!(message.subject, "Re: 😀 ข้อเสนอ");
}
