use std::collections::{BTreeMap, VecDeque, HashMap};
use crate::types::{OrderBook, Side};


#[derive(Default)]
struct Level {
    orders: BTreeMap<u64, i64>,
}

impl Level {
    fn is_empty(&self) -> bool {
        self.orders.is_empty()
    }

    fn first_id(&self) -> Option<u64> {
        self.orders.keys().next().copied()
    }
}

#[derive(Clone, Copy)]
struct OrderRef {
    side: Side,
    price: i64,
}

pub struct OrderBookImpl {
    asks: BTreeMap<i64, Level>,
    bids: BTreeMap<i64, Level>,
    live: HashMap<u64, OrderRef>,

    traded_vol: i64,
    traded_ntnl: i64,
}

impl Default for OrderBookImpl {
    fn default() -> Self { // constructor
        Self {
            asks: BTreeMap::new(),
            bids: BTreeMap::new(),
            live: HashMap::new(),
            traded_vol: 0,
            traded_ntnl: 0,
        }
    }
}

impl OrderBookImpl {

    fn insert_resting(&mut self, id: u64, side: Side, size: i64, price: i64) {
        let book_side: &mut BTreeMap<i64, Level>;

        if matches!(side, Side::Ask) {
            book_side = &mut self.asks;
        } else {
            book_side = &mut self.bids;
        };

        let lvl = book_side.entry(price).or_default();
        lvl.orders.insert(id, size);
        self.live.insert(id, OrderRef { side, price });
    }

    fn remove_empty(side_map: &mut BTreeMap<i64, Level>, price: i64) {
        if let Some(level) = side_map.get(&price) {
            if level.is_empty() {
                drop(level);
                side_map.remove(&price);
            }
        }
    }

    fn match_buy(&mut self, mut id: u64, mut size: i64, px: i64) {
        while size > 0 {
            let best_ask_price = match self.asks.keys().next().copied() {
                Some(p) if p <= px => p,
                _ => break,
            };

            let lvl: &mut Level = self.asks.get_mut(&best_ask_price).expect("price exists");
        
            let resting_id = match lvl.first_id() {
                Some(oid) => oid,
                None => {
                    drop(lvl);
                    self.asks.remove(&best_ask_price);
                    continue;
                }
            };

            let resting_sz = lvl.orders.get_mut(&resting_id).expect("order exists");
            let trade_qty = size.min(*resting_sz);

            self.traded_vol += trade_qty;
            self.traded_ntnl += trade_qty * best_ask_price;

            *resting_sz -= trade_qty;
            size -= trade_qty;


            if *resting_sz == 0 {
                lvl.orders.remove(&resting_id);
                self.live.remove(&resting_id);
            }

            drop(lvl);
            Self::remove_empty(&mut self.asks, best_ask_price);
        }

        if size > 0 {
            self.insert_resting(id, Side::Bid, size, px);
        }
    }

    fn match_sell(&mut self, mut id: u64, mut size: i64, px: i64) {
        while size > 0 {
            let best_bid_price = match self.bids.keys().next_back().copied() {
                Some(p) if p >= px => p,
                _ => break,
            };

            let lvl: &mut Level = self.bids.get_mut(&best_bid_price).expect("price exists");

            let resting_id = match lvl.first_id() {
                Some(oid) => oid,
                None => {
                    drop(lvl);
                    self.bids.remove(&best_bid_price);
                    continue;
                }
            }; 

            let resting_sz = lvl.orders.get_mut(&resting_id).expect("order exists");
            let trade_qty = size.min(*resting_sz);

            self.traded_vol += trade_qty;
            self.traded_ntnl += trade_qty * best_bid_price;

            *resting_sz -= trade_qty;
            size -= trade_qty;


            if *resting_sz == 0 {
                lvl.orders.remove(&resting_id);
                self.live.remove(&resting_id);
            }

            drop(lvl);
            Self::remove_empty(&mut self.asks, best_bid_price);
        }

        if size > 0 {
            self.insert_resting(id, Side::Ask, size, px);
        }
    }
}


impl OrderBook for OrderBookImpl {
    fn new_book() -> Self {
        Self::default()
    }

    fn add_order(&mut self, id: u64, side: Side, size: i64, price: i64) {
        if size <= 0 {
            return;
        }

        if self.live.contains_key(&id) {
            self.cancel_order(id);
        }

        match side {
            Side::Bid => self.match_buy(id, size, price),
            Side::Ask => self.match_sell(id, size, price),
        }
    }

    fn cancel_order(&mut self, id: u64) {
        let Some(OrderRef { side, price }) = self.live.remove(&id) else {
            return; 
        };

        let side_map = match side {
            Side::Ask => &mut self.asks,
            Side::Bid => &mut self.bids,
        };

        if let Some(lvl) = side_map.get_mut(&price) {
            lvl.orders.remove(&id);
        }

        if let Some(level) = side_map.get(&price) {
            if level.is_empty() {
                drop(level);
                side_map.remove(&price);
            }
        }
    } 

    fn get_vol(&self) -> i64 {
        self.traded_vol
    }

    fn get_ntnl_vol(&self) -> i64 {
        self.traded_ntnl
    }
}   