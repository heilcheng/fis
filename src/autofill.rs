//! Saved cards and contact details. Everything lives in one macOS Keychain item, never in
//! the session database, and is typed into a page only when the user picks an entry.
//! Card security codes are never stored.
use std::cell::RefCell;

const SERVICE: &str = "fis Autofill";
const ACCOUNT: &str = "vault";
const RECORD: char = '\u{1e}';
const FIELD: char = '\u{1d}';
const PAIR: char = '\u{1f}';

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// "card" or "contact".
    pub kind: String,
    pub fields: Vec<(String, String)>,
}
impl Entry {
    pub fn get(&self, key: &str) -> &str {
        self.fields.iter().find(|f| f.0 == key).map(|f| f.1.as_str()).unwrap_or("")
    }
    pub fn is_card(&self) -> bool {
        self.kind == "card"
    }
    /// What the list shows. A card never shows more than its last four digits.
    pub fn summary(&self) -> String {
        if self.is_card() {
            let number = self.get("number");
            let tail = &number[number.len().saturating_sub(4)..];
            format!("{}  \u{2022}\u{2022}\u{2022}\u{2022} {tail}", self.get("label"))
        } else {
            let detail = [self.get("email"), self.get("name")].into_iter().find(|v| !v.is_empty()).unwrap_or("");
            format!("{}  {detail}", self.get("label"))
        }
    }
}
fn clean(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).collect::<String>().trim().to_owned()
}
pub fn encode(entries: &[Entry]) -> String {
    entries
        .iter()
        .map(|e| {
            let mut parts = vec![format!("kind{PAIR}{}", clean(&e.kind))];
            parts.extend(e.fields.iter().map(|(k, v)| format!("{}{PAIR}{}", clean(k), clean(v))));
            parts.join(&FIELD.to_string())
        })
        .collect::<Vec<_>>()
        .join(&RECORD.to_string())
}
pub fn decode(text: &str) -> Vec<Entry> {
    text.split(RECORD)
        .filter(|r| !r.is_empty())
        .filter_map(|record| {
            let mut kind = None;
            let mut fields = Vec::new();
            for part in record.split(FIELD) {
                let (key, value) = part.split_once(PAIR)?;
                if key == "kind" {
                    kind = Some(value.to_owned());
                } else {
                    fields.push((key.to_owned(), value.to_owned()));
                }
            }
            Some(Entry { kind: kind?, fields })
        })
        .collect()
}
/// The Luhn checksum every payment card number satisfies.
pub fn luhn(digits: &str) -> bool {
    if digits.len() < 12 || digits.len() > 19 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let sum: u32 = digits
        .bytes()
        .rev()
        .enumerate()
        .map(|(i, b)| {
            let d = (b - b'0') as u32;
            if i % 2 == 1 { if d * 2 > 9 { d * 2 - 9 } else { d * 2 } } else { d }
        })
        .sum();
    sum.is_multiple_of(10)
}
/// Build a card entry from what was typed, or say what is wrong with it.
pub fn card(label: &str, name: &str, number: &str, month: &str, year: &str) -> Result<Entry, &'static str> {
    let digits: String = number.chars().filter(|c| c.is_ascii_digit()).collect();
    if !luhn(&digits) {
        return Err("That card number is not valid.");
    }
    let month: u32 = month.trim().parse().map_err(|_| "The month must be a number from 1 to 12.")?;
    if !(1..=12).contains(&month) {
        return Err("The month must be a number from 1 to 12.");
    }
    let year = match year.trim().parse::<u32>() {
        Ok(y @ 0..=99) => 2000 + y,
        Ok(y @ 2000..=2099) => y,
        _ => return Err("The year must look like 2029 or 29."),
    };
    let label = if clean(label).is_empty() { "Card".to_owned() } else { clean(label) };
    Ok(Entry {
        kind: "card".into(),
        fields: vec![
            ("label".into(), label),
            ("name".into(), clean(name)),
            ("number".into(), digits),
            ("month".into(), format!("{month:02}")),
            ("year".into(), year.to_string()),
        ],
    })
}
fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '<' => out.push_str("\\u003c"),
            '\u{2028}' | '\u{2029}' => {}
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
/// Field name, autocomplete tokens, and a fallback pattern over name, id and placeholder.
const CARD: [(&str, &str, &str); 5] = [
    ("number", "cc-number", "card.?num|cc.?num|cardnumber|card number"),
    ("name", "cc-name", "card.?holder|name.?on.?card|cc.?name|cardname"),
    ("month", "cc-exp-month", "exp.{0,12}month|cc.?month|card.?month"),
    ("year", "cc-exp-year", "exp.{0,12}year|cc.?year|card.?year"),
    ("expiry", "cc-exp", "expir|exp.?date|mm.{0,3}yy|cc.?exp"),
];
const CONTACT: [(&str, &str, &str); 8] = [
    ("email", "email", "e-?mail"),
    ("phone", "tel,tel-national", "phone|mobile|tel"),
    ("street", "street-address,address-line1", "street|address.?(line)?.?1|^address$"),
    ("city", "address-level2", "city|town|suburb"),
    ("region", "address-level1", "state|province|region|county"),
    ("postal", "postal-code", "zip|postal|postcode"),
    ("country", "country,country-name", "country"),
    ("name", "name", "full.?name|your.?name|^name$"),
];
/// A script that fills the entry into the page it runs in and returns how many fields it set.
pub fn script(entry: &Entry) -> String {
    let map = if entry.is_card() { &CARD[..] } else { &CONTACT[..] };
    let mut values: Vec<(String, String)> = entry.fields.iter().filter(|f| f.0 != "label").cloned().collect();
    if entry.is_card() {
        let year = entry.get("year");
        values.push(("expiry".into(), format!("{}/{}", entry.get("month"), &year[year.len().saturating_sub(2)..])));
    }
    let data: Vec<String> = values.iter().map(|(k, v)| format!("{}:{}", quote(k), quote(v))).collect();
    let rules: Vec<String> = map.iter().map(|(k, tokens, pattern)| format!("[{},{},{}]", quote(k), quote(tokens), quote(pattern))).collect();
    format!(
        "((v,rules)=>{{const used=new Set();const all=[...document.querySelectorAll('input,select,textarea')].filter(e=>e.type!=='hidden'&&e.type!=='password'&&!e.disabled&&!e.readOnly&&e.getClientRects().length>0&&getComputedStyle(e).visibility!=='hidden'&&+getComputedStyle(e).opacity>0.05&&e.getBoundingClientRect().width>4&&e.getBoundingClientRect().height>4&&e.getBoundingClientRect().right>0&&e.getBoundingClientRect().left<innerWidth&&e.getBoundingClientRect().bottom+scrollY>0);\
const set=(el,val)=>{{if(!el||!val)return 0;if(el instanceof HTMLSelectElement){{const o=[...el.options].find(o=>[o.value,o.text].some(t=>{{t=t.trim().toLowerCase();const w=val.toLowerCase();return t===w||t===String(+w)||(w.length===4&&t===w.slice(2))}}));if(!o)return 0;el.value=o.value}}else{{const p=el instanceof HTMLTextAreaElement?HTMLTextAreaElement.prototype:HTMLInputElement.prototype;Object.getOwnPropertyDescriptor(p,'value').set.call(el,val)}}\
el.dispatchEvent(new Event('input',{{bubbles:true}}));el.dispatchEvent(new Event('change',{{bubbles:true}}));used.add(el);return 1}};\
let n=0;for(const [key,tokens,pattern] of rules){{const want=tokens.split(',');const test=new RegExp(pattern,'i');const free=all.filter(e=>!used.has(e));\
const el=free.find(e=>want.includes((e.getAttribute('autocomplete')||'').toLowerCase().trim().split(/\\s+/).pop()))||free.find(e=>test.test([e.name,e.id,e.placeholder,e.getAttribute('aria-label')||''].join(' ')));n+=set(el,v[key])}}return n}})({{{}}},[{}])",
        data.join(","),
        rules.join(",")
    )
}
thread_local! {
    static LOADED: RefCell<Option<Vec<Entry>>> = const { RefCell::new(None) };
}
/// Saved entries. The first call reads the Keychain, which may ask the user for access.
pub fn entries() -> Vec<Entry> {
    if let Some(known) = LOADED.with_borrow(Option::clone) {
        return known;
    }
    let found = security_framework::passwords::get_generic_password(SERVICE, ACCOUNT)
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .map(|text| decode(&text))
        .unwrap_or_default();
    LOADED.set(Some(found.clone()));
    found
}
pub fn save(all: Vec<Entry>) -> Result<(), String> {
    let outcome = if all.is_empty() {
        match security_framework::passwords::delete_generic_password(SERVICE, ACCOUNT) {
            Ok(()) => Ok(()),
            // Nothing stored yet is not a failure.
            Err(e) if e.code() == -25300 => Ok(()),
            Err(e) => Err(e),
        }
    } else {
        security_framework::passwords::set_generic_password(SERVICE, ACCOUNT, encode(&all).as_bytes())
    };
    outcome.map_err(|e| e.to_string())?;
    LOADED.set(Some(all));
    Ok(())
}
#[test]
fn cards_are_checked_and_round_trip() {
    // 4242 4242 4242 4242 is a published test number.
    let entry = card("Test", "A Tester", "4242 4242 4242 4242", "4", "29").unwrap();
    assert_eq!(entry.get("number"), "4242424242424242");
    assert_eq!((entry.get("month"), entry.get("year")), ("04", "2029"));
    assert_eq!(entry.summary(), "Test  \u{2022}\u{2022}\u{2022}\u{2022} 4242");
    assert!(card("x", "y", "4242 4242 4242 4241", "4", "29").is_err());
    assert!(card("x", "y", "4242 4242 4242 4242", "13", "29").is_err());
    let contact = Entry { kind: "contact".into(), fields: vec![("label".into(), "Home".into()), ("email".into(), "a@b.example".into())] };
    let all = vec![entry.clone(), contact];
    assert_eq!(decode(&encode(&all)), all);
    let js = script(&entry);
    assert!(js.contains("\"expiry\":\"04/29\"") && js.contains("cc-number") && !js.contains("\"label\":"));
    assert_eq!(quote("a\"</script>"), "\"a\\\"\\u003c/script>\"");
}
