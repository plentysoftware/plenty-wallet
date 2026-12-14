//! Reminders through the shell (`plenty_shell::remind`, which sets each with Android's exact alarms and sets them
//! again after a restart): on the day of a pass at its lead time (3 hours before a flight, 2 before anything else,
//! as the settings say) with **Show pass**, a card about to run out, a gift card running low or with money left
//! before it runs out. Each comes once (0.20.4's `reminded_<key>`, this phone's own). The rules and words are the
//! engine's (`wallet::remind::due`); this plans when each comes and marks it when it's shown.

use plenty_shell::remind::{Button, Event, Reminder};
use wallet::record::Card;

use crate::keep::Wallet;
use crate::phone::Phone;
use crate::w;

const MINUTE: i64 = 60_000;
const DAY: i64 = 86_400_000;

/// The place a reminder opens: the card's screen.
pub fn place(card_id: &str) -> String {
    format!("card:{card_id}")
}

/// The moments a card's reminders could come (the engine says which are due then).
fn moments(c: &Card, t: &Wallet, now: i64, flight: bool) -> Vec<i64> {
    let s = &t.settings;
    let mut out = Vec::new();
    if let Some(at) = c.when_at.filter(|at| *at > now) {
        out.push(at - wallet::remind::lead_ms(flight, s));
    }
    if let Some(ex) = c.expiry.filter(|ex| *ex > now) {
        if s.expiry_days > 0 {
            out.push(ex - s.expiry_days * DAY + MINUTE);
        }
        if s.gift_reminders && c.is_money() {
            out.push(ex - 30 * DAY + MINUTE);
        }
    }
    if s.gift_reminders && c.is_money() {
        out.push(now);
    }
    out
}

/// Every reminder to come, as the shell plans them.
pub fn plan(phone: &dyn Phone, t: &Wallet) -> Vec<Reminder> {
    let now = phone.now();
    let r = t.region(phone);
    let soonest = now + wallet::remind::ALARM_SOONEST_MS;
    let mut out: Vec<Reminder> = Vec::new();
    for c in t.store.all() {
        if c.archived {
            continue;
        }
        let flight = t.is_flight(c, phone);
        for m in moments(c, t, now, flight) {
            let at = m.max(soonest);
            let due =
                wallet::remind::due(&[c], &t.settings, at, &r, &|_| flight, &|k| t.reminded(k));
            for d in due {
                if out.iter().any(|o| o.id == d.key) {
                    continue;
                }
                let mut rem = Reminder::new(&d.key, at, d.notification_id());
                // never an ID card's number: the engine's words never hold one
                rem.title = d.title.clone();
                rem.text = d.text.clone();
                rem.channel = d.channel().into();
                rem.open = place(&d.card_id);
                if d.today {
                    rem.buttons = vec![Button::opens(
                        &format!("show:{}", d.card_id),
                        &w("w_show_pass"),
                        &place(&d.card_id),
                    )];
                }
                out.push(rem);
            }
        }
    }
    out.sort_by_key(|r| r.at);
    out.truncate(plenty_shell::remind::MAX);
    out
}

/// Plans every reminder again (after any change, a start, the takeover, a restart).
pub fn replan(phone: &dyn Phone, t: &Wallet) {
    crate::phone::make_channels(phone);
    let list = plan(phone, t);
    if let Err(e) = phone.plan_reminders(&list) {
        phone.log(&format!("reminders: not planned ({} long)", e.len()));
    }
}

/// The shell's reminder events: one shown (or shown late) is marked so it never comes again; then the plan again.
pub fn event(phone: &dyn Phone, t: &mut Wallet, e: &Event) {
    match e {
        Event::Shown { id } | Event::Late { id, .. } => t.set_reminded(id),
        Event::Missed { id, .. } => t.set_reminded(id),
        _ => {}
    }
    t.save_app();
    replan(phone, t);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::{Fake, MONDAY_8AM};
    use wallet::record::{ID, PASS};

    const HOUR: i64 = 3_600_000;

    #[test]
    fn a_pass_on_the_day_with_show_pass_and_a_card_running_out() {
        let p = Fake::new();
        let mut t = Wallet::default();
        let mut pass = Card::new("Home game", 1);
        pass.id = "p1".into();
        pass.kind = PASS.into();
        pass.when_at = Some(MONDAY_8AM + 10 * HOUR);
        pass.where_ = "Gate 4".into();
        t.store.put(pass);
        let mut card = Card::new("Gym", 1);
        card.id = "c1".into();
        card.expiry = Some(MONDAY_8AM + 30 * DAY);
        t.store.put(card);
        let mut id = Card::new("Licence", 1);
        id.kind = ID.into();
        id.number = "123456".into();
        id.expiry = Some(MONDAY_8AM + 3 * DAY);
        t.store.put(id);
        let plan = plan(&p, &t);
        let pass_r = plan.iter().find(|r| r.id.starts_with("pass-p1-")).unwrap();
        assert_eq!(pass_r.at, MONDAY_8AM + 8 * HOUR, "2 hours before");
        assert_eq!(pass_r.channel, "wallet_today");
        assert_eq!(pass_r.buttons[0].label, "Show pass");
        assert_eq!(pass_r.buttons[0].open, "card:p1");
        assert!(pass_r.text.contains("Gate 4"));
        let exp = plan
            .iter()
            .find(|r| r.id.starts_with("expiry-c1-"))
            .unwrap();
        assert_eq!(exp.at, MONDAY_8AM + 16 * DAY + MINUTE, "two weeks before");
        assert_eq!(exp.channel, "wallet_reminders");
        // the ID card's reminder is there, but never with its number
        let idr = plan.iter().find(|r| r.title == "Licence").unwrap();
        assert!(!idr.text.contains("123456"));
        // once shown it never comes again
        let key = pass_r.id.clone();
        event(&p, &mut t, &Event::Shown { id: key.clone() });
        assert!(t.reminded(&key));
        assert!(!p.planned.borrow().iter().any(|r| r.id == key));
    }

    #[test]
    fn gift_cards_only_when_turned_on() {
        let p = Fake::new();
        let mut t = Wallet::default();
        let mut g = Card::new("Gift", 1);
        g.unit = "AUD".into();
        g.balance = "8".into();
        t.store.put(g);
        assert!(plan(&p, &t).is_empty(), "off by default");
        t.settings.gift_reminders = true;
        let pl = plan(&p, &t);
        assert_eq!(pl.len(), 1);
        assert!(pl[0].text.contains("8.00"));
        assert!(pl[0].at >= MONDAY_8AM + wallet::remind::ALARM_SOONEST_MS);
    }
}
