//! Простая раскладка дерева: поколения по вертикали, персоны по горизонтали.
//!
//! Алгоритм намеренно детерминированный и без внешних зависимостей:
//! 1. Поколение персоны = поколение родителей + 1 (супруги выравниваются).
//! 2. Внутри поколения порядок задаётся порядком родителей в предыдущем
//!    поколении, затем датой рождения и id.
//! 3. Координаты — сетка с фиксированным размером карточки.

use crate::model::*;
use std::collections::HashMap;

pub const NODE_WIDTH: f64 = 196.0;
pub const NODE_HEIGHT: f64 = 64.0;
const GAP_X: f64 = 28.0;
const GAP_Y: f64 = 104.0;

pub fn build_layout(ds: &Dataset) -> Layout {
    let mut gen: HashMap<i64, i32> = ds.persons.iter().map(|p| (p.id, 0)).collect();

    // Итеративная релаксация поколений.
    for _ in 0..64 {
        let mut changed = false;
        for f in &ds.families {
            // супруги на одном уровне
            if let (Some(h), Some(w)) = (f.husband, f.wife) {
                let gh = *gen.get(&h).unwrap_or(&0);
                let gw = *gen.get(&w).unwrap_or(&0);
                let g = gh.max(gw);
                if gen.get(&h).copied().unwrap_or(0) != g {
                    gen.insert(h, g);
                    changed = true;
                }
                if gen.get(&w).copied().unwrap_or(0) != g {
                    gen.insert(w, g);
                    changed = true;
                }
            }
            // дети на поколение ниже родителей
            let parent_gen = f
                .husband
                .and_then(|h| gen.get(&h).copied())
                .into_iter()
                .chain(f.wife.and_then(|w| gen.get(&w).copied()))
                .max();
            if let Some(pg) = parent_gen {
                for c in &f.children {
                    let cur = gen.get(c).copied().unwrap_or(0);
                    if pg + 1 > cur {
                        gen.insert(*c, pg + 1);
                        changed = true;
                    }
                }
            }
        }
        // связь «ребёнок → родитель» из полей персоны (на случай, если семья не собрана)
        for p in &ds.persons {
            let pg = [
                p.father.and_then(|f| gen.get(&f).copied()),
                p.mother.and_then(|m| gen.get(&m).copied()),
            ]
            .into_iter()
            .flatten()
            .max();
            if let Some(pg) = pg {
                if pg + 1 >= ds.persons.len() as i32 {
                    continue;
                }
                let cur = gen.get(&p.id).copied().unwrap_or(0);
                if pg + 1 > cur {
                    gen.insert(p.id, pg + 1);
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }

    let max_gen = gen.values().copied().max().unwrap_or(0);

    // Порядок внутри поколений.
    let mut order: Vec<Vec<i64>> = vec![Vec::new(); (max_gen + 1) as usize];
    let mut pos: HashMap<i64, f64> = HashMap::new(); // «желаемый» x (в индексах)
    let birth_sort: HashMap<i64, i64> = ds
        .persons
        .iter()
        .map(|p| (p.id, p.birth.as_ref().map(|d| d.sort).unwrap_or(i64::MAX / 2)))
        .collect();
    let by_id: HashMap<i64, &Person> = ds.persons.iter().map(|p| (p.id, p)).collect();

    for g in 0..=max_gen {
        let mut ids: Vec<i64> = ds
            .persons
            .iter()
            .filter(|p| gen.get(&p.id).copied().unwrap_or(0) == g)
            .map(|p| p.id)
            .collect();
        let parent_pos = |id: i64| -> f64 {
            let p = match by_id.get(&id) {
                Some(p) => p,
                None => return f64::MAX,
            };
            let pa = p.father.unwrap_or(-1);
            let ma = p.mother.unwrap_or(-1);
            let a = pos.get(&pa).copied();
            let b = pos.get(&ma).copied();
            match (a, b) {
                (Some(x), Some(y)) => (x + y) / 2.0,
                (Some(x), None) => x,
                (None, Some(y)) => y,
                (None, None) => f64::MAX,
            }
        };
        ids.sort_by(|a, b| {
            let ka = parent_pos(*a);
            let kb = parent_pos(*b);
            ka.partial_cmp(&kb)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(birth_sort.get(a).copied().unwrap_or(0).cmp(&birth_sort.get(b).copied().unwrap_or(0)))
                .then(a.cmp(b))
        });
        order[g as usize] = ids.clone();
        for (i, id) in ids.iter().enumerate() {
            pos.insert(*id, i as f64);
        }
    }

    // Координаты.
    let step_x = NODE_WIDTH + GAP_X;
    let step_y = NODE_HEIGHT + GAP_Y;
    let mut nodes = Vec::new();
    let mut max_right = 0.0f64;
    for g in 0..=max_gen {
        for (i, id) in order[g as usize].iter().enumerate() {
            let x = i as f64 * step_x;
            let y = g as f64 * step_y;
            max_right = max_right.max(x + NODE_WIDTH);
            nodes.push(LaidOutNode {
                id: *id,
                x,
                y,
                generation: g,
            });
        }
    }
    nodes.sort_by_key(|n| n.id);

    let height = max_gen as f64 * step_y + NODE_HEIGHT;
    let width = if nodes.is_empty() { 0.0 } else { max_right };

    Layout {
        node_width: NODE_WIDTH,
        node_height: NODE_HEIGHT,
        width,
        height,
        nodes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(id: i64, father: Option<i64>, mother: Option<i64>) -> Person {
        Person {
            id,
            sex: Sex::U,
            surname: String::new(),
            given_name: String::new(),
            patronymic: String::new(),
            alt_surname: String::new(),
            display_name: format!("P{}", id),
            birth: None,
            death: None,
            birth_place: None,
            death_place: None,
            occupation: String::new(),
            phone: String::new(),
            email: String::new(),
            note: String::new(),
            extra: vec![],
            events: vec![],
            photos: vec![],
            father,
            mother,
            spouses: vec![],
            children: vec![],
            siblings: vec![],
        }
    }

    #[test]
    fn generations_and_spouses() {
        let ds = Dataset {
            format: "at5".into(),
            source: String::new(),
            title: String::new(),
            persons: vec![
                p(1, None, None),
                p(2, None, None),
                p(3, Some(1), Some(2)),
                p(4, Some(1), Some(2)),
            ],
            families: vec![
                Family {
                    id: 1,
                    husband: Some(1),
                    wife: Some(2),
                    children: vec![3, 4],
                    marriage: None,
                },
                Family {
                    id: 2,
                    husband: Some(3),
                    wife: None,
                    children: vec![],
                    marriage: None,
                },
            ],
            documents: vec![],
            extra: Default::default(),
        };
        let layout = build_layout(&ds);
        let g: HashMap<i64, i32> = layout.nodes.iter().map(|n| (n.id, n.generation)).collect();
        assert_eq!(g[&1], 0);
        assert_eq!(g[&2], 0);
        assert_eq!(g[&3], 1);
        assert_eq!(g[&4], 1);
        assert!(layout.width > 0.0 && layout.height > 0.0);
    }
}
