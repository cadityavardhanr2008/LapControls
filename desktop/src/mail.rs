//! Looks into a mailbox over IMAP, always encrypted, and only reads: who wrote, about what, and when. What a mail says is never asked for.
use crate::link::Wire;
use base64::Engine;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

const REFUSED: &str = "{host} refused the sign-in";
/// Asking again and again with a wrong password gets people locked out, so a refused sign-in rests for a while.
static RESTING: Mutex<Vec<([String; 3], Instant)>> = Mutex::new(Vec::new());

pub fn unread(host: &str, user: &str, password: &str, folder: &str, most: usize) -> Result<Value, String> {
    let (name, port) = host.trim().rsplit_once(':').map_or((host.trim(), Some(993)), |(name, port)| (name, port.parse().ok()));
    let (me, resting) = ([host, user, password].map(str::to_string), || RESTING.lock().unwrap_or_else(PoisonError::into_inner));
    resting().retain(|(_, since)| since.elapsed() < Duration::from_secs(900));
    if resting().iter().any(|(who, _)| *who == me) {
        return Err(REFUSED.replace("{host}", name));
    }
    let got = look(BufReader::new(Wire::to(name, port.ok_or("This address isn’t right")?, true)?), [user, password, folder], most);
    if got.as_ref().is_err_and(|e| e == REFUSED) {
        resting().push((me, Instant::now()));
    }
    got.map_err(|e| e.replace("{host}", name))
}

fn look(mut wire: BufReader<impl Read + Write>, [user, password, folder]: [&str; 3], most: usize) -> Result<Value, String> {
    let gone = |_| "{host} stopped halfway".to_string();
    // a line break in one of them would begin an order of its own
    if [user, password, folder].iter().any(|w| w.contains(['\r', '\n'])) {
        return Err("The name, the password or the folder has a line break in it".into());
    }
    let quoted = |w: &str| format!("\"{}\"", w.replace('\\', "\\\\").replace('"', "\\\""));
    let mut number = 0;
    let mut ask = |order: String| -> Result<Option<Vec<u8>>, String> {
        number += 1;
        write!(wire.get_mut(), "a{number} {order}\r\n").map_err(gone)?;
        let (mut all, end) = (Vec::new(), format!("a{number} "));
        loop {
            let from = all.len();
            if (&mut wire).take(1 << 20).read_until(b'\n', &mut all).map_err(gone)? == 0 || all.len() > 4 << 20 {
                return Err(gone(std::io::ErrorKind::Other.into()));
            }
            if let Some(said) = all[from..].strip_prefix(end.as_bytes()) {
                let good = said.starts_with(b"OK");
                all.truncate(from);
                return Ok(good.then_some(all));
            }
            // "{12}" at the end of a line: 12 bytes follow that may look like anything
            let more = std::str::from_utf8(&all[from..]).ok().and_then(|l| l.trim_end().strip_suffix('}')?.rsplit_once('{')?.1.parse::<u64>().ok());
            if let Some(more) = more {
                (&mut wire).take(more.min(1 << 20)).read_to_end(&mut all).map_err(gone)?;
            }
        }
    };
    ask(format!("LOGIN {} {}", quoted(user), quoted(password)))?.ok_or(REFUSED)?;
    // EXAMINE is SELECT that can’t change anything
    ask(format!("EXAMINE {}", quoted(folder)))?.ok_or("There is no such folder in this mailbox")?;
    let found = ask("UID SEARCH UNSEEN".into())?.ok_or("{host} can’t search this folder")?;
    let found = String::from_utf8_lossy(&found);
    let ids: Vec<&str> = found.lines().filter_map(|l| l.strip_prefix("* SEARCH")).flat_map(str::split_whitespace).filter(|id| id.bytes().all(|b| b.is_ascii_digit())).collect();
    let mut list = Vec::new();
    if !ids.is_empty() {
        let last = ids[ids.len().saturating_sub(most)..].join(",");
        let mails = ask(format!("UID FETCH {last} (INTERNALDATE BODY.PEEK[HEADER.FIELDS (FROM SUBJECT)])"))?.ok_or("{host} doesn’t show these mails")?;
        list = String::from_utf8_lossy(&mails).split("\n* ").filter(|m| m.contains("FETCH")).map(mail).collect();
        list.sort_by_key(|m| std::cmp::Reverse(m["at"].as_i64()));
    }
    let _ = ask("LOGOUT".into());
    Ok(json!({ "unread": ids.len(), "list": list }))
}

fn mail(words: &str) -> Value {
    let words = words.replace("\r\n", "\n").replace("\n ", " ").replace("\n\t", " "); // long lines are folded
    let field = |name: &str| words.lines().find_map(|l| l.get(..name.len()).filter(|n| n.eq_ignore_ascii_case(name)).map(|_| plain(l[name.len()..].trim()))).unwrap_or_default();
    let from = field("from:");
    let name = from.split('<').next().unwrap_or_default().trim().trim_matches('"').trim();
    let at = words.split("INTERNALDATE \"").nth(1).and_then(|w| w.split('"').next()).and_then(when);
    json!({ "from": if name.is_empty() { from.trim_matches(['<', '>', ' ']) } else { name }, "subject": field("subject:"), "at": at })
}

/// "17-Jul-2026 02:44:25 -0700" in milliseconds since 1970.
fn when(words: &str) -> Option<i64> {
    let mut parts = words.split_whitespace();
    let (date, time, zone) = (parts.next()?, parts.next()?, parts.next()?);
    let mut date = date.split('-');
    let (day, month, year) = (date.next()?.parse::<i64>().ok()?, date.next()?, date.next()?.parse::<i64>().ok()?);
    let month = "JanFebMarAprMayJunJulAugSepOctNovDec".find(month)? as i64 / 3 + 1;
    let (y, m) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + day - 719_469;
    let time = time.split(':').try_fold(0, |sum, p| Some(sum * 60 + p.parse::<i64>().ok()?))?;
    let zone = zone.parse::<i64>().ok()?;
    Some((days * 86400 + time - (zone / 100 * 60 + zone % 100) * 60) * 1000)
}

/// "=?UTF-8?B?…?=" is how a mail writes letters beyond plain English.
fn plain(words: &str) -> String {
    let (mut out, mut rest, mut coded) = (String::new(), words, false);
    while let Some(start) = rest.find("=?") {
        let mut parts = rest[start + 2..].splitn(4, '?');
        let (Some(set), Some(way), Some(text), Some(after)) = (parts.next(), parts.next(), parts.next(), parts.next()) else { break };
        let Some(after) = after.strip_prefix('=') else { break };
        let bytes = if way.eq_ignore_ascii_case("b") { base64::engine::general_purpose::STANDARD.decode(text).unwrap_or_default() } else { unquoted(text) };
        if !(coded && rest[..start].trim().is_empty()) { // the space between two of them only separates them
            out.push_str(&rest[..start]);
        }
        // shortcut: every other set of letters is read as Latin-1; a real table once someone gets mail in one of them
        out.push_str(&if set.to_ascii_lowercase().starts_with("utf-8") { String::from_utf8_lossy(&bytes).into_owned() } else { bytes.iter().map(|b| *b as char).collect() });
        (rest, coded) = (after, true);
    }
    out + rest
}

fn unquoted(text: &str) -> Vec<u8> {
    let (mut out, mut bytes) = (Vec::new(), text.bytes());
    while let Some(b) = bytes.next() {
        out.push(match b {
            b'_' => b' ',
            b'=' => {
                let mut digit = || bytes.next().and_then(|d| (d as char).to_digit(16)).unwrap_or_default() as u8;
                digit() * 16 + digit()
            }
            b => b,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{TcpListener, TcpStream};

    /// A mailbox with these answers, one for each order. What it was asked comes back.
    fn mailbox(answers: &'static [&'static str]) -> (BufReader<TcpStream>, std::thread::JoinHandle<Vec<String>>) {
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let wire = TcpStream::connect(door.local_addr().unwrap()).unwrap();
        let there = std::thread::spawn(move || {
            let (mut tcp, _) = door.accept().unwrap();
            tcp.write_all(b"* OK hello\r\n").unwrap();
            let mut lines = BufReader::new(tcp.try_clone().unwrap()).lines();
            answers.iter().map_while(|answer| {
                let order = lines.next()?.ok()?;
                tcp.write_all(answer.replace("TAG", order.split(' ').next()?).as_bytes()).ok()?;
                Some(order)
            }).collect()
        });
        (BufReader::new(wire), there)
    }

    #[test]
    fn tells_who_wrote_and_changes_nothing() {
        let (wire, there) = mailbox(&[
            "TAG OK in\r\n", "* 9 EXISTS\r\nTAG OK [READ-ONLY]\r\n", "* SEARCH 3 7 8\r\nTAG OK\r\n",
            "* 1 FETCH (UID 7 INTERNALDATE \"17-Jul-2026 02:44:25 -0700\" BODY[HEADER.FIELDS (FROM SUBJECT)] {74}\r\nFrom: \"Weil, Jonas\" <jonas@example.com>\r\nSubject: Photos\r\n of the lake\r\n\r\n)\r\n* 2 FETCH (UID 8 INTERNALDATE \"18-Jul-2026 00:00:00 +0530\" BODY[HEADER.FIELDS (FROM SUBJECT)] {82}\r\nSubject: =?UTF-8?B?4LCa4LGG?= =?utf-8?Q?=C3=A9_a?= b\r\nFrom: <library@example.com>\r\n\r\n      )\r\nTAG OK\r\n",
            "* BYE\r\nTAG OK\r\n",
        ]);
        let got = look(wire, ["me@example.com", "a \"b\\", "INBOX"], 2).unwrap();
        assert_eq!(got["unread"], 3);
        assert_eq!(got["list"][1], json!({ "from": "Weil, Jonas", "subject": "Photos of the lake", "at": 1_784_281_465_000i64 }));
        assert_eq!((&got["list"][0]["from"], &got["list"][0]["subject"]), (&json!("library@example.com"), &json!("చెé a b")));
        let asked = there.join().unwrap();
        assert_eq!(asked[0], r#"a1 LOGIN "me@example.com" "a \"b\\""#);
        assert_eq!(asked[3], "a4 UID FETCH 7,8 (INTERNALDATE BODY.PEEK[HEADER.FIELDS (FROM SUBJECT)])");
        assert!(asked[1].starts_with("a2 EXAMINE"));
    }

    #[test]
    fn says_what_is_wrong() {
        let (wire, _there) = mailbox(&["TAG NO bad password\r\n"]);
        assert_eq!(look(wire, ["me", "x", "INBOX"], 2).unwrap_err(), REFUSED);
        let (wire, _there) = mailbox(&[]);
        assert!(look(wire, ["me", "x\r\na2 DELETE INBOX", "INBOX"], 2).unwrap_err().contains("line break"));
    }
}
