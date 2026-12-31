use std::hash::{Hash, Hasher};

use super::{
    Command, Primitive,
    motion::{Look, hash},
};

/// A surface of a model: commands that belong together and never change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shell {
    /// Stands for all of its commands.
    look: u64,
    commands: Vec<Command>,
    /// Commands without polygons that leave everything as all of them do.
    outcome: Vec<Command>,
    pub(super) plan: Option<Plan>,
}

/// What the commands of a surface come to, if they are as those of the game's models.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Plan {
    /// The slot with the matrices for all of its points.
    pub slot: u8,
    pub strips: Vec<Strip>,
    /// The commands that set colours.
    pub paints: Vec<Command>,
    /// The lowest and the highest coordinates of its points.
    ends: [[i16; 3]; 2],
}

/// Points that form polygons together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Strip {
    pub primitive: Primitive,
    pub points: Vec<ShellPoint>,
}

/// A point of a surface. What it does not say is as it was before the surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ShellPoint {
    pub corner: [i16; 3],
    pub texture: Option<[i16; 2]>,
    /// Number of the command that sets its colour.
    pub paint: Option<u16>,
}

impl Shell {
    /// Creates a surface from its commands.
    pub fn new(commands: Vec<Command>) -> Self {
        let mut look = Look::default();
        for command in &commands {
            hash(command, 0, &mut look);
        }

        let plan = Plan::new(&commands);
        let outcome = match &plan {
            Some(plan) => plan.outcome(),
            None => commands.clone(),
        };
        Self {
            look: look.finish(),
            commands,
            outcome,
            plan,
        }
    }

    /// Returns all of its commands.
    pub fn commands(&self) -> &[Command] {
        &self.commands
    }

    /// Returns commands without polygons that leave everything as all of them do.
    pub(super) fn outcome(&self) -> &[Command] {
        &self.outcome
    }
}

impl Hash for Shell {
    fn hash<State: Hasher>(&self, state: &mut State) {
        self.look.hash(state);
    }
}

impl Plan {
    fn new(commands: &[Command]) -> Option<Self> {
        let [Command::Begin(first), Command::Restore(slot), rest @ ..] = commands else {
            return None;
        };

        let mut plan = Self {
            slot: *slot,
            strips: vec![Strip::new(*first)],
            paints: Vec::new(),
            ends: [[i16::MAX; 3], [i16::MIN; 3]],
        };
        let mut corner: Option<[i16; 3]> = None;
        let mut texture = None;
        let mut paint = None;
        let mut is_open = true;

        for command in rest {
            match command {
                Command::Begin(primitive) => {
                    plan.strips.push(Strip::new(*primitive));
                    is_open = true;
                    continue;
                }
                Command::End => {
                    is_open = false;
                    continue;
                }
                Command::Normal(_) | Command::Colour(_) => {
                    paint = Some(u16::try_from(plan.paints.len()).ok()?);
                    plan.paints.push(command.clone());
                    continue;
                }
                Command::TexturePoint(point) => {
                    texture = Some(*point);
                    continue;
                }
                Command::Vertex([Some(x), Some(y), Some(z)]) => corner = Some([*x, *y, *z]),
                Command::Vertex(parts) => {
                    let old = corner?;
                    corner = Some([0, 1, 2].map(|at| parts[at].unwrap_or(old[at])));
                }
                Command::VertexBy(distance) => {
                    let old = corner?;
                    corner = Some([0, 1, 2].map(|at| old[at].wrapping_add(distance[at])));
                }
                _ => return None,
            }

            if !is_open {
                return None;
            }
            let corner = corner?;
            let [lowest, highest] = plan.ends;
            plan.ends = [
                std::array::from_fn(|axis| lowest[axis].min(corner[axis])),
                std::array::from_fn(|axis| highest[axis].max(corner[axis])),
            ];
            plan.strips.last_mut()?.points.push(ShellPoint {
                corner,
                texture,
                paint,
            });
        }

        // What is set last has to belong to the last point.
        let last = plan.strips.last()?.points.last()?;
        (!is_open && last.texture == texture).then_some(plan)
    }

    /// Returns the corners of a box around all of its points.
    pub fn hull(&self) -> [[i16; 3]; 8] {
        std::array::from_fn(|corner| {
            std::array::from_fn(|axis| self.ends[corner >> axis & 1][axis])
        })
    }

    pub fn last_point(&self) -> Option<&ShellPoint> {
        self.strips.last()?.points.last()
    }

    fn outcome(&self) -> Vec<Command> {
        let last = self.last_point();
        let primitive = self.strips.last().map(|strip| strip.primitive);

        let mut commands = Vec::new();
        commands.extend(primitive.map(Command::Begin));
        commands.push(Command::Restore(self.slot));
        commands.extend(self.paints.last().cloned());
        if let Some(point) = last {
            commands.extend(point.texture.map(Command::TexturePoint));
            commands.push(Command::Vertex(point.corner.map(Some)));
        }
        commands
    }
}

impl Strip {
    const fn new(primitive: Primitive) -> Self {
        Self {
            primitive,
            points: Vec::new(),
        }
    }
}
