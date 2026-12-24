use engine::GameKind;

#[derive(Debug, Clone, Copy)]
pub struct Preset {
    pub name: &'static str,
    pub query: &'static str,
}

pub fn for_game(game: GameKind) -> &'static [Preset] {
    match game {
        GameKind::Arithmetic => &[
            Preset {
                name: "Easy",
                query: "add=10-99&mul=2-20&tries=1&duration=60",
            },
            Preset {
                name: "Hard",
                query: "add=99-999&mul=10-99&tries=1&duration=60",
            },
        ],
        GameKind::LinearAlgebra => &[
            Preset {
                name: "2D",
                query: "len2=1-20&tries=1&duration=60",
            },
            Preset {
                name: "3D",
                query: "len3=1-20&tries=1&duration=60",
            },
        ],
        GameKind::Bayes => &[Preset {
            name: "Default",
            query: "pos=1-50,1-50&tries=1&duration=60",
        }],
    }
}
