//! The running game: its data, its scenes, and the router that connects them.
//!
//! A [`Game`] advances one script segment or one player's choice at a time. It is
//! an ordinary value, so any moment of it can be kept and continued from.

mod battle;
mod battlefield;
mod blueprints;
mod button;
mod card;
mod chart;
mod config;
mod crew_editor;
mod crowd;
mod curtain;
mod cutscene;
mod data;
mod dialogue;
mod dock;
mod drawer;
mod effects;
mod encounter;
mod fighter_editor;
mod flight;
mod formation;
mod game;
mod gate_map;
mod glints;
mod help;
mod input;
mod inquiry;
mod library;
mod logo;
mod map;
mod module_editor;
mod movie;
mod naming;
mod port;
mod purse;
mod ranking;
mod results;
mod save_screen;
mod scroller;
mod ship_menu;
mod showroom;
mod sorting;
mod sounds;
mod status;
mod table;
mod title;
mod title_menu;
mod turntable;
mod voyage;
mod weapon_editor;
mod world;

pub use battle::{
    Battle, BattleEvent, Board, Command, Crew, EventLabel, Field, Foe, Key, Melee, MeleeOrder,
    Movement, Orders, Outcome, Retreat, Vessel, Weapon,
};
pub use battlefield::{Battlefield, HULL_COUNT, Hull, Look};
pub use blueprints::{
    Blueprint, BlueprintKind, BlueprintShop, ShopButtons, ShopLabels, ShopQuestion, ShopRow,
    ShopStage,
};
pub use button::{Button, Face};
pub use card::{Card, MORE_SLOT_COUNT, PlayTime, SLOT_COUNT, Slot, Summary};
pub use chart::{Landmark, Place, Route, Situation};
pub use config::{ConfigScreen, Setting, SettingOption};
pub use crew_editor::{
    Candidate, Comparison, CrewButtons, CrewEditor, CrewLabels, CrewQuestion, CrewRow, Duty,
    PostChart, Profile, SortMenu, Subject,
};
pub use curtain::Curtain;
pub use cutscene::{Actor, Area, CameraPose, Cutscene, Light};
pub use data::{GameData, LoadError};
pub use dialogue::{
    Choices, Dialogue, Figure, Font, Glyph, Item, Layer, Mark, Plate, Portrait, Shake, Stage,
    TextSpeed,
};
pub use dock::{Bill, Dock, DockPage, DockShip, Part, SortKey};
pub use drawer::{Drawer, DrawerStage};
pub use effects::{Dice, EffectTable, Effects, Particle};
pub use encounter::{Display, Encounter, Enemy};
pub use fighter_editor::{
    Fighter, FighterEditor, FighterFilter, FighterLabels, FighterMenu, FighterQuestion, FighterRow,
    FighterTraits, HANGAR_LIMIT,
};
pub use flight::{Flight, Shot, Viewpoint};
pub use formation::{
    Cell, Formation, FormationButtons, FormationLabels, FormationQuestion, FormationStage,
};
pub use game::{Choice, Event, Game, Pending, SceneState};
pub use gate_map::{GateMap, GateSign, GateSymbol};
pub use glints::Glints;
pub use help::{
    Article, HelpButtons, HelpLabel, HelpList, HelpLook, HelpPlace, HelpScreen, HelpSign, HelpStage,
};
pub use input::{Buttons, Input, Typed, Wheel};
pub use inquiry::Inquiry;
pub use library::{Bookmark, Category, Details, Library, Record};
pub use logo::{Emblem, Logo};
pub use map::{Sheet, Sign, StarMap, Symbol};
pub use module_editor::{
    CATEGORY_COUNT, Fitting, Hold, Module, ModuleEditor, ModuleLabels, ModuleQuestion, ModuleRow,
    SHAPE_COUNT, Selection, Trait,
};
pub use movie::{Movie, Reel};
pub use naming::{Cursor, Naming};
pub use port::{Entry, Header, Mode, Motion, Offer, Outlook, Panel, Port, Site, Vista};
pub use purse::{CREDIT_LIMIT, credits, set_credits};
pub use ranking::{RankedFleet, Ranking, RankingButtons};
pub use results::{Headline, Promotion, Results, Tally};
pub use save_screen::{Errand, Message, Notice, Phase, SaveScreen, file_number};
pub use scroller::Scroller;
pub use ship_menu::{DockButtons, DockStage, Labels, Question, ShipMenu};
pub use showroom::{DockRow, Flip, Menu, Order, Showroom};
pub use sounds::Sounds;
pub use status::{StatusScreen, Totals};
pub use table::DataTable;
pub use title::Title;
pub use title_menu::{Label, Page, TitleMenu};
pub use turntable::Turntable;
pub use voyage::{Gauges, Scenery, Unit, Voyage};
pub use weapon_editor::{
    Armament, WEAPON_CLASS_COUNT, WeaponEditor, WeaponLabels, WeaponQuestion, WeaponRow,
    WeaponSlot, WeaponTraits,
};
pub use world::{POST_COUNT, SHIP_COUNT, Ship, World, WorldHost};
