use shared::data::{
    area::{AreaLevel, ThreatLevel},
    character::CharacterId,
    character_status::{StatusId, StatusTagSet},
    item::ItemSlot,
    modifier::ModifiableValue,
    skill::{RestoreType, SkillId, SkillRange, SkillType},
    stat_effect::{DamageType, DamageTypeMap},
    values::{Damage, NonNegative},
};

#[derive(Debug, Clone)]
pub enum GameEvent {
    Hit(HitEvent),
    Kill {
        target: CharacterId,
    },
    AreaCompleted {
        area_level: AreaLevel,
        is_boss: bool,
    },
    WaveCompleted(AreaLevel),
    ThreatIncreased(ThreatLevel),
    StatusApplied(StatusEvent),
    Restored(RestoreEvent), // MaximumLife(CharacterId),
    Tick {
        tick_number: usize,
    },
}

#[derive(Debug, Clone)]
pub struct HitEvent {
    pub source: CharacterId,
    pub target: CharacterId,

    pub trigger_depth: u8,
    pub skill_id: SkillId,
    pub item_slot: Option<ItemSlot>,

    pub skill_type: SkillType,
    pub range: SkillRange,
    pub crit_damage: Option<Damage>,
    pub is_blocked: bool,
    pub is_hurt: bool,

    pub damage: DamageTypeMap<ModifiableValue<Damage>>,
}
#[derive(Debug, Clone)]
pub struct StatusEvent {
    pub source: CharacterId,
    pub target: CharacterId,

    pub trigger_depth: u8,
    pub skill_id: SkillId,

    pub status_id: StatusId,
    pub damage_type: Option<DamageType>,
    pub debuff: bool,
    pub tags: StatusTagSet,
    pub skill_type: SkillType,

    pub is_evaded: bool,
    pub is_max_stacks: bool,

    pub value: ModifiableValue<Damage>,
    pub duration: ModifiableValue<NonNegative>,
    pub stacks: usize,
}

#[derive(Debug, Clone)]
pub struct RestoreEvent {
    pub source: CharacterId,
    pub target: CharacterId,

    pub trigger_depth: u8,
    pub skill_id: SkillId,

    pub restore_type: RestoreType,
    pub skill_type: SkillType,

    pub value: NonNegative,
}

#[derive(Debug, Default)]
pub struct EventsQueue {
    events: Vec<GameEvent>,
}

impl EventsQueue {
    pub fn new() -> Self {
        Self { events: Vec::new() }
    }

    pub fn register_event(&mut self, event: GameEvent) {
        self.events.push(event)
    }

    pub fn consume_events(&mut self) -> Vec<GameEvent> {
        std::mem::take(&mut self.events)
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }
}
