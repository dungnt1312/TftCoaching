//! The game's own Team Planner code ("Paste from clipboard" in the in-game Team Planner): the
//! champions of a team only (no hexes, stars or items). Riot does not document it; the layout
//! below matches real client exports and several open-source generators:
//! - v2 (current sets): `02` + 10 slots × 3 lowercase hex digits + set name (`TFTSet19`);
//! - v1 (old sets, ids < 256): `01` + 10 slots × 2 hex digits + set name; decoded only.
//! A slot holds the champion's `team_planner_code`; unused slots are zero and come last.
//! Sources:
//! - https://github.com/nkhoit/tftkit
//! - https://github.com/prokjs/tft-tool-set-19/blob/HEAD/crates/tft-core/src/team_code.rs
//! - https://github.com/ericchen1121/tft84-planner/pull/5 (real client export in its tests)
//! - https://gist.github.com/bangingheads/243e396f78be1a4d49dc0577abf57a0b (v1)
//! - https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/v1/tftchampions-teamplanner.json
//! The per-champion code comes from the MetaTFT set lookup (`codeValue`, equal to CommunityDragon's
//! `team_planner_code`), see `meta_snapshot_builder`.

use crate::meta_snapshot::MetaSnapshot;
use crate::team_planner_board::TeamBoard;

/// Champions one code can hold.
pub const MAX_UNITS: usize = 10;
/// Highest id that fits a v2 slot (3 hex digits); 0 means "empty slot".
const MAX_CODE: u16 = 0xfff;
/// Set name the PBE client writes instead of the real one; accepted on import.
const PBE_SET_NAME: &str = "None";

/// Code for champions `codes` of set `set_name` ("TFTSet19"), in the given order. The same
/// champion twice counts once. `None` when the team is empty, has more than `MAX_UNITS` champions
/// (nothing is silently dropped) or a champion has no known code.
pub fn encode(set_name: &str, codes: &[Option<u16>]) -> Option<String> {
    let mut unique: Vec<u16> = Vec::with_capacity(MAX_UNITS);
    for code in codes {
        let code = code.filter(|c| (1..=MAX_CODE).contains(c))?;
        if !unique.contains(&code) {
            unique.push(code);
        }
    }
    if unique.is_empty() || unique.len() > MAX_UNITS || set_name.is_empty() {
        return None;
    }
    unique.resize(MAX_UNITS, 0);
    let slots: String = unique.iter().map(|c| format!("{c:03x}")).collect();
    Some(format!("02{slots}{set_name}"))
}

/// Reads a v1 / v2 code: `(set name, champion codes in slot order)`, empty slots skipped.
pub fn decode(code: &str) -> Option<(String, Vec<u16>)> {
    let code = code.trim();
    let digits = match code.get(..2)? {
        "01" => 2,
        "02" => 3,
        _ => return None,
    };
    let rest = &code[2..];
    let slots = rest.get(..digits * MAX_UNITS)?;
    let set_name = &rest[slots.len()..];
    let valid_set = !set_name.is_empty() && set_name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !valid_set || !slots.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let mut codes = Vec::new();
    for i in 0..MAX_UNITS {
        let value = u16::from_str_radix(&slots[i * digits..(i + 1) * digits], 16).ok()?;
        if value != 0 && !codes.contains(&value) {
            codes.push(value);
        }
    }
    (!codes.is_empty()).then(|| (set_name.to_string(), codes))
}

/// Team Planner code of `units` (snapshot ids) for the snapshot's set; see `encode` for `None`.
pub fn code_for_units(s: &MetaSnapshot, units: &[String]) -> Option<String> {
    let codes: Vec<Option<u16>> = units.iter().map(|u| s.units.get(u).and_then(|info| info.planner_code)).collect();
    encode(&s.set_name, &codes)
}

/// Board from a code of the snapshot's set (first hexes, 1★, no items: the code has no positions).
/// `None` for another set's code (ids are reused between sets) or when no champion is known.
pub fn board_from_code(s: &MetaSnapshot, code: &str) -> Option<TeamBoard> {
    let (set_name, codes) = decode(code)?;
    if set_name != s.set_name && set_name != PBE_SET_NAME {
        return None;
    }
    let mut board = TeamBoard::default();
    for code in codes {
        // Several ids can share a code (forms of one champion): the shortest id is the base one.
        let unit = s.units.iter().filter(|(_, u)| u.planner_code == Some(code) && u.cost >= 1 && !u.traits.is_empty()).map(|(id, _)| id).min_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));
        if let Some(unit) = unit {
            board.add(unit);
        }
    }
    (!board.is_empty()).then_some(board)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meta_snapshot::UnitInfo;

    /// Real PBE client export (payload quoted in tft84-planner's tests): Vladimir, Thresh, Locke,
    /// Kayle, Yorick, Mel, Swain, Olaf by their Set 19 codes.
    const CLIENT_PAYLOAD: &str = "0243a43241440d43f41942d447000000";
    const CLIENT_CODES: [u16; 8] = [0x43a, 0x432, 0x414, 0x40d, 0x43f, 0x419, 0x42d, 0x447];

    fn some(codes: &[u16]) -> Vec<Option<u16>> {
        codes.iter().copied().map(Some).collect()
    }

    #[test]
    fn encodes_like_the_game_client() {
        assert_eq!(encode("TFTSet19", &some(&CLIENT_CODES)), Some(format!("{CLIENT_PAYLOAD}TFTSet19")));
        // Set 18 ids from CommunityDragon: Ahri 1001, Cinderling 1015 (`3f7`), Pebbles 1065 (`429`).
        assert_eq!(encode("TFTSet18", &some(&[1001, 1015, 1065])).unwrap(), "023e93f7429000000000000000000000TFTSet18");
        // The same champion twice (two forms sharing a code) fills one slot.
        assert_eq!(encode("TFTSet19", &some(&[1001, 1001])).unwrap(), "023e9000000000000000000000000000TFTSet19");
    }

    #[test]
    fn refuses_what_the_game_cannot_load() {
        assert_eq!(encode("TFTSet19", &[]), None);
        assert_eq!(encode("TFTSet19", &[Some(1001), None]), None, "a champion without a code");
        assert_eq!(encode("TFTSet19", &some(&[0])), None);
        assert_eq!(encode("TFTSet19", &some(&[0x1000])), None);
        let eleven: Vec<u16> = (1001..1012).collect();
        assert_eq!(encode("TFTSet19", &some(&eleven)), None, "more than 10 champions");
        assert!(encode("TFTSet19", &some(&eleven[..10])).is_some());
    }

    #[test]
    fn decodes_v2_and_v1() {
        // The PBE client really ends its export with "None".
        assert_eq!(decode(&format!(" {CLIENT_PAYLOAD}None\n")), Some(("None".into(), CLIENT_CODES.to_vec())));
        let code = encode("TFTSet19", &some(&CLIENT_CODES)).unwrap();
        assert_eq!(decode(&code.to_uppercase().replace("TFTSET", "TFTSet")), Some(("TFTSet19".into(), CLIENT_CODES.to_vec())));
        // v1 code published for a Set 13 comp (seemeta.com): 9 champions, last slot empty.
        let (set, codes) = decode("01122E0834040238073B00TFTSet13").unwrap();
        assert_eq!((set.as_str(), codes), ("TFTSet13", vec![0x12, 0x2e, 0x08, 0x34, 0x04, 0x02, 0x38, 0x07, 0x3b]));
        for bad in ["", "02", "03000000000000000000000000000000TFTSet19", "02zzz000000000000000000000000000TFTSet19", "02000000000000000000000000000000TFTSet19", "023e9000000000000000000000000000", "3:DA_Ahri19:1:"] {
            assert_eq!(decode(bad), None, "{bad}");
        }
    }

    #[test]
    fn snapshot_round_trip() {
        let mut s = MetaSnapshot { set_name: "TFTSet19".into(), ..Default::default() };
        let unit = |name: &str, code: Option<u16>| UnitInfo { name: name.into(), cost: 2, traits: vec!["t".into()], planner_code: code, ..Default::default() };
        s.units.insert("DA_Ahri19".into(), unit("Ahri", Some(1001)));
        s.units.insert("DA_Nidalee19".into(), unit("Nidalee", Some(1053)));
        s.units.insert("DA_Nidalee19_Cougar".into(), unit("Nidalee", Some(1053)));
        s.units.insert("DA_NoCode19".into(), unit("?", None));
        let ids = |list: &[&str]| list.iter().map(|u| u.to_string()).collect::<Vec<_>>();

        let code = code_for_units(&s, &ids(&["DA_Nidalee19_Cougar", "DA_Ahri19", "DA_Nidalee19"])).unwrap();
        assert_eq!(code, "0241d3e9000000000000000000000000TFTSet19");
        assert_eq!(code_for_units(&s, &ids(&["DA_Ahri19", "DA_NoCode19"])), None);
        assert_eq!(code_for_units(&s, &ids(&["DA_Ahri19", "unknown"])), None);

        let board = board_from_code(&s, &code).unwrap();
        assert_eq!(board.units(), ids(&["DA_Nidalee19", "DA_Ahri19"]), "base form, slot order");
        assert!(board_from_code(&s, &code.replace("TFTSet19", "None")).is_some());
        assert!(board_from_code(&s, &code.replace("TFTSet19", "TFTSet18")).is_none(), "another set reuses the ids");
        assert!(board_from_code(&s, "02fff000000000000000000000000000TFTSet19").is_none());
    }
}
