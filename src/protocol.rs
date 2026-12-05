// Offline MQTT 3.1.1 control-frame classifier. No account data or network.
pub fn classify(raw: &str) -> &'static str {
    let text: String = raw.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    if !text.is_ascii() || text.len() > 8 || text.len() % 2 != 0 { return "Chỉ nhập gói điều khiển nhỏ, tối đa 4 byte."; }
    let bytes: Result<Vec<u8>, _> = (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i+2],16)).collect();
    match bytes.as_deref() {
        Ok([0xc0,0]) => "MQTT PINGREQ — yêu cầu heartbeat",
        Ok([0xd0,0]) => "MQTT PINGRESP — phản hồi heartbeat",
        Ok([0x40,2,a,b]) if *a != 0 || *b != 0 => "MQTT PUBACK — xác nhận gói PUBLISH, không xác nhận người nhận đã nhận tin nhắn",
        _ => "Không nhận diện được gói điều khiển MQTT trong phạm vi bản thử nghiệm.",
    }
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn control_packets() { assert!(classify("C0 00").contains("PINGREQ")); assert!(classify("D000").contains("PINGRESP")); assert!(classify("40 02 00 01").contains("PUBACK")); assert!(!classify("40 02 00 00").contains("PUBACK")); }
}
