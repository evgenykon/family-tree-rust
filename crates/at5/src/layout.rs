//! Раскладка дерева: поколения по вертикали, персоны и супружеские пары по горизонтали.
//!
//! Алгоритм детерминированный, без внешних зависимостей:
//! 1. Поколение персоны = поколение родителей + 1; супруги всегда на одном поколении
//!    (итеративная релаксация).
//! 2. Супруги (связанные браком) объединяются в кластеры — внутри поколения
//!    кластер ставится одним блоком, поэтому пары всегда стоят рядом и линия
//!    брака не разрывается.
//! 3. Кластеры одного поколения сортируются по «якорю» — средней позиции
//!    родителей в предыдущем поколении (дети под родителями), затем по дате
//!    рождения и id. Кластеры без родителей — в конце ряда.
//! 4. Координаты — сетка с фиксированным размером карточки.

use crate::model::*;
use std::collections::HashMap;

pub const NODE_WIDTH: f64 = 196.0;
pub const NODE_HEIGHT: f64 = 64.0;
const GAP_X: f64 = 28.0;
const GAP_Y: f64 = 104.0;
/// Дополнительный зазор (в шагах) между кластерами, чтобы пары визуально выделялись.
const CLUSTER_GAP: f64 = 0.35;

fn find(parent: &mut HashMap<i64, i64>, x: i64) -> i64 {
    let p = *parent.get(&x).unwrap_or(&x);
    if p == x {
        return x;
    }
    let root = find(parent, p);
    parent.insert(x, root);
    root
}

fn union(parent: &mut HashMap<i64, i64>, a: i64, b: i64) {
    let ra = find(parent, a);
    let rb = find(parent, b);
    if ra != rb {
        // меньший root — стабильный представитель
        let (lo, hi) = if ra < rb { (ra, rb) } else { (rb, ra) };
        parent.insert(hi, lo);
    }
}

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
                    if pg + 1 > cur && pg + 1 < ds.persons.len() as i32 {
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

    let max_gen = gen.values().copied().max().unwrap_or(0) as usize;

    // Кластеры супругов (union-find по бракам).
    let mut uf: HashMap<i64, i64> = ds.persons.iter().map(|p| (p.id, p.id)).collect();
    for f in &ds.families {
        if let (Some(h), Some(w)) = (f.husband, f.wife) {
            if uf.contains_key(&h) && uf.contains_key(&w) {
                union(&mut uf, h, w);
            }
        }
    }

    let by_id: HashMap<i64, &Person> = ds.persons.iter().map(|p| (p.id, p)).collect();
    let birth_rank: HashMap<i64, i64> = ds
        .persons
        .iter()
        .map(|p| {
            (
                p.id,
                p.birth.as_ref().map(|d| d.sort).unwrap_or(i64::MAX / 2),
            )
        })
        .collect();

    // Позиции в ряду (индексы).
    let mut pos: HashMap<i64, f64> = HashMap::new();

    for g in 0..=max_gen {
        // Кластеры этого поколения.
        let mut clusters: HashMap<i64, Vec<i64>> = HashMap::new();
        for p in &ds.persons {
            if gen.get(&p.id).copied().unwrap_or(0) as usize != g {
                continue;
            }
            let root = find(&mut uf, p.id);
            clusters.entry(root).or_default().push(p.id);
        }

        // Внутри кластера: мужчины, затем женщины, затем остальные; по дате рождения/id.
        for members in clusters.values_mut() {
            members.sort_by(|a, b| {
                let sex_rank = |id: i64| match by_id.get(&id).map(|p| p.sex) {
                    Some(Sex::M) => 0,
                    Some(Sex::F) => 1,
                    _ => 2,
                };
                sex_rank(*a)
                    .cmp(&sex_rank(*b))
                    .then(
                        birth_rank
                            .get(a)
                            .copied()
                            .unwrap_or(0)
                            .cmp(&birth_rank.get(b).copied().unwrap_or(0)),
                    )
                    .then(a.cmp(b))
            });
        }

        // Якорь кластера — средняя позиция родителей его членов (из прошлых рядов).
        let anchor_of = |members: &Vec<i64>| -> Option<f64> {
            let mut sum = 0.0;
            let mut count = 0.0;
            for id in members {
                let p = match by_id.get(id) {
                    Some(p) => p,
                    None => continue,
                };
                let mut local = Vec::new();
                if let Some(f) = p.father.and_then(|f| pos.get(&f).copied()) {
                    local.push(f);
                }
                if let Some(m) = p.mother.and_then(|m| pos.get(&m).copied()) {
                    local.push(m);
                }
                if !local.is_empty() {
                    sum += local.iter().sum::<f64>() / local.len() as f64;
                    count += 1.0;
                }
            }
            if count > 0.0 {
                Some(sum / count)
            } else {
                None
            }
        };

        let mut list: Vec<(i64, Vec<i64>, Option<f64>)> = clusters
            .into_iter()
            .map(|(root, members)| {
                let anchor = anchor_of(&members);
                (root, members, anchor)
            })
            .collect();

        let min_birth = |members: &Vec<i64>| -> i64 {
            members
                .iter()
                .filter_map(|id| birth_rank.get(id).copied())
                .min()
                .unwrap_or(i64::MAX / 2)
        };
        let min_id = |members: &Vec<i64>| -> i64 { members.iter().copied().min().unwrap_or(0) };

        // Сначала «якорные» кластеры по позиции родителей, затем корневые.
        list.sort_by(|a, b| match (a.2, b.2) {
            (Some(x), Some(y)) => x
                .partial_cmp(&y)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(min_birth(&a.1).cmp(&min_birth(&b.1)))
                .then(min_id(&a.1).cmp(&min_id(&b.1))),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => min_birth(&a.1)
                .cmp(&min_birth(&b.1))
                .then(min_id(&a.1).cmp(&min_id(&b.1))),
        });

        // Раскладка кластеров слева направо; стараемся центрировать под якорем.
        let mut cursor = 0.0f64;
        for (_, members, anchor) in list.iter() {
            let n = members.len() as f64;
            let start = match anchor {
                Some(anchor) => (*anchor - (n - 1.0) / 2.0).max(cursor),
                None => cursor,
            };
            // округляем до целых индексов, чтобы карточки не наезжали
            let start_idx = start.round();
            for (i, id) in members.iter().enumerate() {
                pos.insert(*id, start_idx + i as f64);
            }
            cursor = start_idx + (n - 1.0) + 1.0 + CLUSTER_GAP;
        }
    }

    // Координаты.
    let step_x = NODE_WIDTH + GAP_X;
    let step_y = NODE_HEIGHT + GAP_Y;
    let mut nodes = Vec::new();
    let mut max_right = 0.0f64;
    for p in &ds.persons {
        let g = gen.get(&p.id).copied().unwrap_or(0);
        let idx = pos.get(&p.id).copied().unwrap_or(0.0);
        let x = idx * step_x;
        let y = g as f64 * step_y;
        max_right = max_right.max(x + NODE_WIDTH);
        nodes.push(LaidOutNode {
            id: p.id,
            x,
            y,
            generation: g,
        });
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

    fn dataset(persons: Vec<Person>, families: Vec<Family>) -> Dataset {
        Dataset {
            format: "at5".into(),
            source: String::new(),
            title: String::new(),
            persons,
            families,
            documents: vec![],
            extra: Default::default(),
        }
    }

    #[test]
    fn generations_and_spouses() {
        let ds = dataset(
            vec![
                p(1, None, None),
                p(2, None, None),
                p(3, Some(1), Some(2)),
                p(4, Some(1), Some(2)),
            ],
            vec![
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
        );
        let layout = build_layout(&ds);
        let g: HashMap<i64, i32> = layout.nodes.iter().map(|n| (n.id, n.generation)).collect();
        assert_eq!(g[&1], 0);
        assert_eq!(g[&2], 0);
        assert_eq!(g[&3], 1);
        assert_eq!(g[&4], 1);
        assert!(layout.width > 0.0 && layout.height > 0.0);
    }

    #[test]
    fn spouses_are_adjacent_and_children_under_parents() {
        // 1+2 супруги с общими детьми, 5+6 — другая пара;
        // у 3 (ребёнок пары 1+2) свой супруг 7, у которого нет родителей.
        let ds = dataset(
            vec![
                p(1, None, None),
                p(2, None, None),
                p(3, Some(1), Some(2)),
                p(4, Some(1), Some(2)),
                p(5, None, None),
                p(6, None, None),
                p(7, None, None),
            ],
            vec![
                Family {
                    id: 1,
                    husband: Some(1),
                    wife: Some(2),
                    children: vec![3, 4],
                    marriage: None,
                },
                Family {
                    id: 2,
                    husband: Some(5),
                    wife: Some(6),
                    children: vec![],
                    marriage: None,
                },
                Family {
                    id: 3,
                    husband: Some(7),
                    wife: Some(3),
                    children: vec![],
                    marriage: None,
                },
            ],
        );
        let layout = build_layout(&ds);
        let n: HashMap<i64, &LaidOutNode> = layout.nodes.iter().map(|x| (x.id, x)).collect();
        let step = NODE_WIDTH + GAP_X;
        // супруги 1 и 2 рядом (соседние индексы)
        assert!((n[&1].x - n[&2].x).abs() <= step + 0.01);
        // супруги 7 и 3 рядом и на одном поколении
        assert_eq!(n[&7].generation, n[&3].generation);
        assert!((n[&7].x - n[&3].x).abs() <= step + 0.01);
        // дети 3,4 на поколении ниже родителей
        assert_eq!(n[&3].generation, 1);
        assert_eq!(n[&4].generation, 1);
        assert!(n[&3].y > n[&1].y);
    }
}
