/// Returns the name of the scene that a script route leads to.
///
/// Several routes lead to the same scene and differ in the view it opens with.
pub const fn route_name(route: u16) -> Option<&'static str> {
    let name = match route {
        1 => "SPACEPORT, view 0",
        2 => "SPACEPORT, view 1",
        3 => "SPACEPORT, view 11",
        4 => "SPACEPORT, view 6",
        5 => "MAP3",
        6 => "MAP4",
        7 => "NAVI",
        8 => "TEXT",
        9 => "ENCOUNTER",
        10 => "SHIPMENU, mode 0",
        11 => "SHIPMENU, mode 2",
        12 => "PLAN, mode 0",
        13 => "PLAN, mode 1",
        14 => "PLAN, mode 2",
        15 => "system reset 1",
        16 => "RESULT",
        17 => "HELPG",
        18 => "LIBRARY, page 0",
        19 => "LIBRARY, page 1",
        20 => "LIBRARY, page 2",
        21 => "LIBRARY, page 3",
        22 => "FORMATION",
        23 => "RANKING",
        24 | 27 => "SAVE",
        25 => "system reset 2",
        26 => "MOVIE",
        _ => return None,
    };

    Some(name)
}
