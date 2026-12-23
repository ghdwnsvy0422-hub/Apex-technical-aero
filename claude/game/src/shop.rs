use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Finish,
    Helmet,
    Suit,
    Wheels,
    Sparks,
    Smoke,
    Crew,
}

impl Kind {
    pub const ALL: [Kind; 7] = [Kind::Finish, Kind::Helmet, Kind::Suit, Kind::Wheels, Kind::Sparks, Kind::Smoke, Kind::Crew];
}

#[derive(PartialEq, Debug, Deserialize)]
pub struct Goods {
    pub id: String,
    pub kind: Kind,
    pub name: String,
    pub price: u32,
    pub colours: Vec<String>,
    #[serde(default)]
    pub metal: f32,
    #[serde(default)]
    pub rough: f32,
    #[serde(default)]
    pub coat: f32,
    #[serde(default)]
    pub strength: f32,
}

#[derive(Debug, Deserialize)]
pub struct Pack {
    pub id: String,
    pub name: String,
    pub credits: u32,
    pub won: u32,
}

#[derive(Debug, Deserialize)]
pub struct Catalogue {
    pub goods: Vec<Goods>,
    pub packs: Vec<Pack>,
}

impl Catalogue {
    pub fn find(&self, id: &str) -> Option<&Goods> {
        self.goods.iter().find(|goods| goods.id == id)
    }

    pub fn of(&self, kind: Kind) -> impl Iterator<Item = &Goods> {
        self.goods.iter().filter(move |goods| goods.kind == kind)
    }
}

pub fn catalogue() -> &'static Catalogue {
    static ALL: LazyLock<Catalogue> = LazyLock::new(|| serde_json::from_str(include_str!("../data/shop.json")).expect("the shop list is valid"));
    &ALL
}

#[derive(Clone, PartialEq, Default, Debug)]
pub struct Dress {
    worn: BTreeMap<Kind, &'static Goods>,
}

impl Dress {
    pub fn get(&self, kind: Kind) -> Option<&'static Goods> {
        self.worn.get(&kind).copied()
    }

    pub fn put(&mut self, goods: &'static Goods) {
        self.worn.insert(goods.kind, goods);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refusal {
    Poor,
    Owned,
    Unknown,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer {
    Paid,
    Cancelled,
    Failed,
}

pub trait Till {
    fn ask(&mut self, order: u64) -> Answer;
}

#[derive(Default)]
pub struct TestTill;

impl Till for TestTill {
    fn ask(&mut self, _order: u64) -> Answer {
        Answer::Paid
    }
}

#[derive(Clone, PartialEq, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Wallet {
    pub credits: u32,
    owned: BTreeSet<String>,
    worn: BTreeMap<Kind, String>,
    orders: BTreeMap<u64, String>,
    next: u64,
    asked: u64,
    filled: Option<u64>,
}

impl Wallet {
    pub fn owns(&self, id: &str) -> bool {
        self.owned.contains(id)
    }

    pub fn wears(&self, id: &str) -> bool {
        self.worn.values().any(|worn| worn == id)
    }

    pub fn earn(&mut self, credits: u32) {
        self.credits = self.credits.saturating_add(credits);
    }

    pub fn buy(&mut self, id: &str) -> Result<(), Refusal> {
        let goods = catalogue().find(id).ok_or(Refusal::Unknown)?;
        if self.owns(id) {
            return Err(Refusal::Owned);
        }
        self.credits = self.credits.checked_sub(goods.price).ok_or(Refusal::Poor)?;
        self.owned.insert(id.into());
        Ok(())
    }

    pub fn wear(&mut self, id: &str) {
        let Some(goods) = catalogue().find(id).filter(|_| self.owns(id)) else { return };
        if self.wears(id) {
            self.worn.remove(&goods.kind);
        } else {
            self.worn.insert(goods.kind, id.into());
        }
    }

    pub fn dress(&self) -> Dress {
        let mut dress = Dress::default();
        self.worn.values().filter(|id| self.owns(id)).filter_map(|id| catalogue().find(id)).for_each(|goods| dress.put(goods));
        dress
    }

    pub fn order(&mut self, pack: &str) -> Option<u64> {
        catalogue().packs.iter().find(|known| known.id == pack)?;
        self.next += 1;
        self.orders.insert(self.next, pack.into());
        Some(self.next)
    }

    pub fn is_filled(&self, day: u64) -> bool {
        self.filled == Some(day)
    }

    pub fn refill(&mut self, pack: &str, day: u64) -> Option<u64> {
        if self.is_filled(day) {
            return None;
        }
        self.asked = day;
        self.order(pack)
    }

    pub fn open_orders(&self) -> Vec<u64> {
        self.orders.keys().copied().collect()
    }

    pub fn settle(&mut self, order: u64, answer: Answer) -> bool {
        let Some(id) = self.orders.remove(&order) else { return false };
        let pack = catalogue().packs.iter().find(|pack| pack.id == id).filter(|_| answer == Answer::Paid);
        let Some(pack) = pack else { return false };
        self.earn(pack.credits);
        self.filled = Some(self.asked);
        true
    }
}
