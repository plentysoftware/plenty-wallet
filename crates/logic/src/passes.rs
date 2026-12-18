//! Pass updates (0.20.4's `PassUpdates`): asking whoever issued a pass for a newer copy, with Apple's web service,
//! only for passes with an https address, a token, a type and a serial; redirects followed only over https and
//! never to this phone's network; a 304 is nothing new; a newer copy must be the same pass. The network is reached
//! only through [`Http`] (plenty-sync's https-only fetch on the phone, a fake in tests), with redirects handed back
//! so each is checked here.

use std::sync::{Mutex, MutexGuard};

use wallet::pkpass::{self, Outcome};

use crate::keep::Wallet;
use crate::phone::Phone;

/// One answer: the status, a redirect's `Location`, and the body.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Answer {
    /// The HTTP status.
    pub status: u16,
    /// Where a redirect goes.
    pub location: Option<String>,
    /// The body (at most `pkpass::MAX_UPDATE_BYTES`).
    pub body: Vec<u8>,
}

/// The network, as pass updates need it: one GET, redirects not followed.
pub trait Http {
    /// Fetches `url` with these headers.
    fn get(&self, url: &str, headers: &[(String, String)]) -> Result<Answer, String>;
}

fn lock(kept: &Mutex<Wallet>) -> MutexGuard<'_, Wallet> {
    kept.lock().unwrap_or_else(|e| e.into_inner())
}

/// Asks for one card's newer pass. The card is updated when there is one.
pub fn check_one(phone: &dyn Phone, http: &dyn Http, kept: &Mutex<Wallet>, id: &str) -> Outcome {
    let (old, bytes, kept_at, r) = {
        let t = lock(kept);
        let Some(c) = t.store.get(id) else {
            return Outcome::Cant;
        };
        let r = t.region(phone);
        let Some(bytes) = t.read_file(&c.pass) else {
            return Outcome::Cant;
        };
        let Ok(p) = pkpass::parse(&bytes, &phone.language(), &r) else {
            return Outcome::Cant;
        };
        (p, bytes, t.file_changed_at(&c.pass), r)
    };
    let Some(req) = pkpass::update_request(&old, kept_at) else {
        return Outcome::Cant;
    };
    if !req.url.to_ascii_lowercase().starts_with("https://") || pkpass::host_is_local(&req.url) {
        return Outcome::Cant;
    }
    let mut url = req.url.clone();
    let mut answer = None;
    for _ in 0..=pkpass::MAX_REDIRECTS {
        let Ok(a) = http.get(&url, &req.headers) else {
            return Outcome::Cant;
        };
        if (300..400).contains(&a.status) && a.status != 304 {
            match a
                .location
                .as_deref()
                .and_then(|l| pkpass::redirect(&url, l))
            {
                Some(next) => {
                    url = next;
                    continue;
                }
                None => return Outcome::Cant,
            }
        }
        answer = Some(a);
        break;
    }
    let Some(a) = answer else {
        return Outcome::Cant;
    };
    let out = pkpass::read_update(&old, &bytes, a.status, &a.body, &phone.language(), &r);
    if let Outcome::Updated(new_bytes, fresh) = &out {
        let mut t = lock(kept);
        if let Some(c) = t.store.get(id).cloned() {
            let card = pkpass::apply_update(&c, fresh, "", phone.now());
            crate::act::pass_updated(phone, &mut t, id, card, new_bytes.clone());
        }
    }
    out
}

/// The cards whose passes are checked now (yours, not archived, not long gone, with a pass that can be updated).
pub fn checked_ids(phone: &dyn Phone, t: &Wallet) -> Vec<String> {
    let now = phone.now();
    t.store
        .all()
        .into_iter()
        .filter(|c| pkpass::checked(c, now))
        .map(|c| c.id.clone())
        .collect()
}

/// Checks every pass (Check now, whatever the connection; or the background job, as Pass updates allows). How
/// many were updated.
pub fn check_all(phone: &dyn Phone, http: &dyn Http, kept: &Mutex<Wallet>, by_hand: bool) -> usize {
    let ids = {
        let t = lock(kept);
        if !by_hand && !pkpass::updates_allowed(&t.settings.pass_updates, phone.on_wifi()) {
            return 0;
        }
        checked_ids(phone, &t)
    };
    let mut n = 0;
    for id in &ids {
        if !matches!(check_one(phone, http, kept, id), Outcome::Updated(..)) {
            continue;
        }
        n += 1;
        // in the background: a notice that it changed (0.20.4's "Updated with the latest…"); Check now says so itself
        if !by_hand {
            let name = lock(kept).store.get(id).map(|c| c.name.clone());
            if let Some(name) = name {
                phone.notify(&crate::phone::Note {
                    id: updated_note_id(id),
                    channel: "wallet_today".into(),
                    title: name,
                    text: crate::w("w_pass_updated"),
                });
            }
        }
    }
    let mut t = lock(kept);
    t.own.passes_checked = phone.now();
    t.save_app();
    n
}

/// A pass update's notice number: one for each pass (a newer update replaces it), clear of the reminders' numbers.
pub fn updated_note_id(id: &str) -> i32 {
    let h = id
        .bytes()
        .fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    700_000 + i32::try_from(h % 100_000).unwrap_or(0)
}

/// Check now's dialog: "2 passes updated" or that none were.
pub fn checked_words(n: usize) -> String {
    crate::count("w_n_updated", n as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::Fake;
    use std::cell::RefCell;

    struct Net {
        asked: RefCell<Vec<String>>,
        answers: RefCell<Vec<Answer>>,
    }

    impl Http for Net {
        fn get(&self, url: &str, _h: &[(String, String)]) -> Result<Answer, String> {
            self.asked.borrow_mut().push(url.into());
            let mut a = self.answers.borrow_mut();
            if a.is_empty() {
                Err("offline".into())
            } else {
                Ok(a.remove(0))
            }
        }
    }

    #[test]
    fn nothing_without_a_pass_and_the_setting_is_honoured() {
        let mut p = Fake::new();
        let mut t = Wallet::default();
        t.store.put(wallet::record::Card::new("Gym", 1));
        t.settings.pass_updates = "wifi".into();
        let kept = Mutex::new(t);
        let net = Net {
            asked: RefCell::new(Vec::new()),
            answers: RefCell::new(Vec::new()),
        };
        p.wifi = false;
        assert_eq!(check_all(&p, &net, &kept, false), 0);
        assert_eq!(check_all(&p, &net, &kept, true), 0);
        assert!(
            net.asked.borrow().is_empty(),
            "a card without a pass isn't asked about"
        );
        assert_eq!(checked_words(2), "2 passes updated");
    }
}
