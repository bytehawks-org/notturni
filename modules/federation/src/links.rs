//! The link state machine (design section 4): pure code, without I/O.
//!
//! Direction of sharing: **the requester shares with the receiver**. In a `one_way` link the
//! requester answers the searches of the receiver (`share_out`) and the receiver queries the
//! requester (`share_in`). Nothing flows the other way. A `two_way` link sets both flags on both sides.

use crate::peers::PeerKind;

macro_rules! names {
    ($(#[$doc:meta])* $name:ident { $($variant:ident => $text:literal),+ $(,)? }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name {
            $($variant),+
        }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            pub fn as_str(self) -> &'static str {
                match self {
                    $($name::$variant => $text),+
                }
            }

            pub fn parse(value: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|v| v.as_str() == value)
            }
        }
    };
}

names!(
    /// Who sent the request, seen from this instance.
    Direction { Outbound => "outbound", Inbound => "inbound" }
);
names!(Mode { OneWay => "one_way", TwoWay => "two_way" });
names!(State {
    PendingOut => "pending_out",
    PendingIn => "pending_in",
    Active => "active",
    Rejected => "rejected",
    Cancelled => "cancelled",
    Expired => "expired",
    Revoked => "revoked",
});

impl State {
    /// A pending or active link: at most one per peer.
    pub fn is_open(self) -> bool {
        matches!(self, State::PendingOut | State::PendingIn | State::Active)
    }

    /// The name used between instances, where "pending" has no direction.
    pub fn wire(self) -> &'static str {
        match self {
            State::PendingOut | State::PendingIn => "pending",
            other => other.as_str(),
        }
    }
}

/// What this instance does for an active link.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Shares {
    /// This instance answers the searches of the peer.
    pub share_out: bool,
    /// This instance queries the peer.
    pub share_in: bool,
}

/// The flags of an active link, from the point of view of the side given by `direction`.
pub fn shares(direction: Direction, mode: Mode) -> Shares {
    match (mode, direction) {
        (Mode::TwoWay, _) => Shares { share_out: true, share_in: true },
        // the requester shares with the receiver
        (Mode::OneWay, Direction::Outbound) => Shares { share_out: true, share_in: false },
        (Mode::OneWay, Direction::Inbound) => Shares { share_out: false, share_in: true },
    }
}

/// The allowed combinations: platform to platform in both modes, solo to platform one way, solo to
/// solo two way. A platform never links to a solo instance.
pub fn kinds_allowed(requester: PeerKind, receiver: PeerKind, mode: Mode) -> bool {
    match (requester, receiver) {
        (PeerKind::Platform, PeerKind::Platform) => true,
        (PeerKind::Solo, PeerKind::Platform) => mode == Mode::OneWay,
        (PeerKind::Solo, PeerKind::Solo) => mode == Mode::TwoWay,
        (PeerKind::Platform, PeerKind::Solo) => false,
    }
}

/// [`kinds_allowed`] for a link seen from this instance.
pub fn link_allowed(direction: Direction, local: PeerKind, peer: PeerKind, mode: Mode) -> bool {
    match direction {
        Direction::Outbound => kinds_allowed(local, peer, mode),
        Direction::Inbound => kinds_allowed(peer, local, mode),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// The local administrator accepts a received request with this mode.
    LocalAccept(Mode),
    LocalReject,
    /// The local administrator revokes an active link or cancels an own request.
    LocalRevoke,
    /// The local administrator blocks the peer.
    Block,
    /// The peer reports that it accepted our request with this mode.
    RemoteAccept(Mode),
    RemoteReject,
    /// The peer revoked or cancelled.
    RemoteRevoke,
    /// The peer reports that the request expired.
    RemoteExpired,
    /// The 30 days of a pending request are over.
    Expire,
    /// An accepted request cannot be activated here (limit, kind): it ends as revoked.
    Refuse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Repeated or irrelevant event: nothing to write.
    Unchanged,
    Changed {
        state: State,
        mode: Option<Mode>,
        shares: Shares,
    },
}

/// The event is not allowed in the current state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Invalid;

/// The current link, as far as the state machine needs it.
#[derive(Debug, Clone, Copy)]
pub struct Link {
    pub direction: Direction,
    pub state: State,
    pub requested: Mode,
    /// The granted mode; set once the link was active.
    pub mode: Option<Mode>,
}

/// The only way a link changes. Closed links never reopen and no event widens what was requested.
pub fn transition(link: Link, event: Event) -> Result<Outcome, Invalid> {
    use State::*;
    let Link { direction, state, requested, mode } = link;
    let close = |state| Ok(Outcome::Changed { state, mode, shares: Shares::default() });
    let activate = |granted: Mode| {
        // one way is always within a request; two way only if it was asked for
        if granted == Mode::TwoWay && requested != Mode::TwoWay {
            return Err(Invalid);
        }
        Ok(Outcome::Changed { state: Active, mode: Some(granted), shares: shares(direction, granted) })
    };
    match (event, state) {
        (Event::LocalAccept(granted), PendingIn) => activate(granted),
        (Event::RemoteAccept(granted), PendingOut) => activate(granted),
        (Event::LocalAccept(granted), Active) if direction == Direction::Inbound && mode == Some(granted) => {
            Ok(Outcome::Unchanged)
        }
        (Event::RemoteAccept(granted), Active) if direction == Direction::Outbound && mode == Some(granted) => {
            Ok(Outcome::Unchanged)
        }
        (Event::LocalAccept(_) | Event::RemoteAccept(_), _) => Err(Invalid),

        (Event::LocalReject, PendingIn) | (Event::RemoteReject, PendingOut) => close(Rejected),
        (Event::LocalReject, Rejected) | (Event::RemoteReject, Rejected) => Ok(Outcome::Unchanged),
        (Event::RemoteReject, Active) => close(Revoked),
        (Event::LocalReject | Event::RemoteReject, _) => Err(Invalid),

        (Event::LocalRevoke, PendingOut) => close(Cancelled),
        // a received request is answered with a rejection, not revoked
        (Event::LocalRevoke, PendingIn) => Err(Invalid),
        (Event::RemoteRevoke, PendingOut | PendingIn) => close(Cancelled),
        (Event::Block, PendingOut) => close(Cancelled),
        (Event::Block, PendingIn) => close(Rejected),
        (Event::LocalRevoke | Event::RemoteRevoke | Event::Block, Active) => close(Revoked),
        (Event::LocalRevoke | Event::RemoteRevoke | Event::Block, _) => Ok(Outcome::Unchanged),

        (Event::Expire, PendingOut | PendingIn) => close(Expired),
        (Event::RemoteExpired, PendingOut) => close(Expired),
        (Event::RemoteExpired, Active) => close(Revoked),
        (Event::Expire | Event::RemoteExpired, _) => Ok(Outcome::Unchanged),

        (Event::Refuse, PendingOut | Active) => close(Revoked),
        (Event::Refuse, _) => Ok(Outcome::Unchanged),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Direction::{Inbound, Outbound};
    use Mode::{OneWay, TwoWay};
    use State::*;

    #[test]
    fn the_requester_shares_with_the_receiver() {
        let flags = |d, m| {
            let s = shares(d, m);
            (s.share_out, s.share_in)
        };
        assert_eq!(flags(Outbound, OneWay), (true, false), "requester");
        assert_eq!(flags(Inbound, OneWay), (false, true), "receiver");
        assert_eq!(flags(Outbound, TwoWay), (true, true));
        assert_eq!(flags(Inbound, TwoWay), (true, true));
    }

    #[test]
    fn only_the_documented_kinds_are_allowed() {
        use PeerKind::{Platform, Solo};
        for (requester, receiver, mode, allowed) in [
            (Platform, Platform, OneWay, true),
            (Platform, Platform, TwoWay, true),
            (Solo, Platform, OneWay, true),
            (Solo, Platform, TwoWay, false),
            (Platform, Solo, OneWay, false),
            (Platform, Solo, TwoWay, false),
            (Solo, Solo, OneWay, false),
            (Solo, Solo, TwoWay, true),
        ] {
            assert_eq!(kinds_allowed(requester, receiver, mode), allowed, "{requester:?} {receiver:?} {mode:?}");
            assert_eq!(link_allowed(Outbound, requester, receiver, mode), allowed);
            assert_eq!(link_allowed(Inbound, receiver, requester, mode), allowed);
        }
    }

    #[test]
    fn solo_instances_link_only_in_two_ways() {
        use PeerKind::Solo;
        for direction in Direction::ALL.iter().copied() {
            assert!(link_allowed(direction, Solo, Solo, TwoWay), "{direction:?}");
            assert!(!link_allowed(direction, Solo, Solo, OneWay), "downgrade {direction:?}");
        }
    }

    /// The expected result of every event in every state, for a two way request.
    /// `Some(state)`: change; `None`: unchanged; `Err`: refused.
    #[test]
    fn transition_table() {
        type Expected = Result<Option<State>, Invalid>;
        let same: Expected = Ok(None);
        let no: Expected = Err(Invalid);
        let to = |s| -> Expected { Ok(Some(s)) };
        // columns: PendingOut, PendingIn, Active, Rejected, Cancelled, Expired, Revoked
        let table: [(Event, [Expected; 7]); 10] = [
            (Event::LocalAccept(TwoWay), [no, to(Active), same, no, no, no, no]),
            (Event::RemoteAccept(TwoWay), [to(Active), no, same, no, no, no, no]),
            (Event::LocalReject, [no, to(Rejected), no, same, no, no, no]),
            (Event::RemoteReject, [to(Rejected), no, to(Revoked), same, no, no, no]),
            (Event::LocalRevoke, [to(Cancelled), no, to(Revoked), same, same, same, same]),
            (Event::RemoteRevoke, [to(Cancelled), to(Cancelled), to(Revoked), same, same, same, same]),
            (Event::Block, [to(Cancelled), to(Rejected), to(Revoked), same, same, same, same]),
            (Event::Expire, [to(Expired), to(Expired), same, same, same, same, same]),
            (Event::RemoteExpired, [to(Expired), same, to(Revoked), same, same, same, same]),
            (Event::Refuse, [to(Revoked), same, to(Revoked), same, same, same, same]),
        ];
        for (event, row) in table {
            for (state, expected) in State::ALL.iter().copied().zip(row) {
                // an active link accepts a repeated decision only on the side that took it
                let direction = match (event, state) {
                    (Event::LocalAccept(_), Active) | (_, PendingIn) => Inbound,
                    _ => Outbound,
                };
                let mode = (state == Active).then_some(TwoWay);
                let result = transition(Link { direction, state, requested: TwoWay, mode }, event);
                let got = result.map(|o| match o {
                    Outcome::Unchanged => None,
                    Outcome::Changed { state, shares: flags, mode } => {
                        let expected = match (state, mode) {
                            (Active, Some(m)) => shares(direction, m),
                            _ => Shares::default(),
                        };
                        assert_eq!(flags, expected, "{event:?} {state:?}");
                        Some(state)
                    }
                });
                assert_eq!(got, expected, "{event:?} in {state:?}");
            }
        }
    }

    #[test]
    fn a_downgrade_adds_no_exposure_and_nothing_widens_a_request() {
        let pending = |direction, state, requested| Link { direction, state, requested, mode: None };
        let granted = |link, event| match transition(link, event) {
            Ok(Outcome::Changed { shares, .. }) => Some((shares.share_out, shares.share_in)),
            _ => None,
        };
        let requester = pending(Outbound, PendingOut, TwoWay);
        assert_eq!(granted(requester, Event::RemoteAccept(OneWay)), Some((true, false)));
        let receiver = pending(Inbound, PendingIn, TwoWay);
        assert_eq!(granted(receiver, Event::LocalAccept(OneWay)), Some((false, true)));
        for (link, event) in [
            (pending(Outbound, PendingOut, OneWay), Event::RemoteAccept(TwoWay)),
            (pending(Inbound, PendingIn, OneWay), Event::LocalAccept(TwoWay)),
        ] {
            assert_eq!(transition(link, event), Err(Invalid));
        }
        // an active link never changes its mode
        let active = Link { direction: Outbound, state: Active, requested: TwoWay, mode: Some(OneWay) };
        assert_eq!(transition(active, Event::RemoteAccept(TwoWay)), Err(Invalid));
    }
}
