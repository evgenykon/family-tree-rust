//! Раскладка дерева в стиле «tidy tree»: родители по центру над своими детьми,
//! поколения по вертикали, супруги — одним блоком.
//!
//! Алгоритм детерминированный, без внешних зависимостей:
//! 1. Поколение персоны = поколение родителей + 1; супруги всегда на одном
//!    поколении (итеративная релаксация).
//! 2. Супруги объединяются в «юнит» (union-find по бракам); внутри юнита
//!    мужчина слева, женщина справа, значит линия брака всегда короткая.
//! 3. У каждого юнита есть родительский юнит (семья отца, иначе матери — по
//!    члену юнита, у которого известны родители). Получается лес деревьев.
//! 4. Обход в глубину: листья занимают последовательные позиции, родительский
//!    юнит ставится по центру между первым и последним ребёнком, но не левее
//!    уже занятого места в своём поколении. Дерево получается компактным.
//! 5. Координаты — сетка с фиксированным размером карточки.

use crate::model::*;
use std::collections::{HashMap, HashSet};

pub const NODE_WIDTH: f64 = 196.0;
pub const NODE_HEIGHT: f64 = 64.0;
const GAP_X: f64 = 28.0;
const GAP_Y: f64 = 104.0;
/// Дополнительный зазор (в шагах) между юнитами, чтобы пары визуально выделялись.
const CLUSTER_GAP: f64 = 0.0;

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
        let (lo, hi) = if ra < rb { (ra, rb) } else { (rb, ra) };
        parent.insert(hi, lo);
    }
}

struct Placer<'a> {
    members: &'a [Vec<i64>],
    unit_gen: &'a [i32],
    kids_of: &'a [Vec<usize>],
    next_free: Vec<f64>,
    x: Vec<f64>,
    state: Vec<u8>, // 0 — не размещён, 1 — в процессе, 2 — готово
}

impl<'a> Placer<'a> {
    fn place(&mut self, u: usize) {
        if self.state[u] != 0 {
            return;
        }
        self.state[u] = 1;
        let g = self.unit_gen[u].max(0) as usize;
        let width = self.members[u].len() as f64;

        let kids: Vec<usize> = self.kids_of[u]
            .iter()
            .copied()
            .filter(|&c| self.state[c] == 0)
            .collect();

        if kids.is_empty() {
            let start = self.next_free[g];
            self.x[u] = start;
            self.next_free[g] = start + width + CLUSTER_GAP;
        } else {
            for &c in &kids {
                self.place(c);
            }
            let first = kids
                .iter()
                .map(|&c| self.x[c])
                .fold(f64::INFINITY, f64::min);
            let last = kids
                .iter()
                .map(|&c| self.x[c] + self.members[c].len() as f64 - 1.0)
                .fold(f64::NEG_INFINITY, f64::max);
            let center = (first + last) / 2.0;
            let mut start = center - (width - 1.0) / 2.0;
            if start < self.next_free[g] {
                start = self.next_free[g];
            }
            self.x[u] = start;
            self.next_free[g] = start + width + CLUSTER_GAP;
        }
        self.state[u] = 2;
    }
}

pub fn build_layout(ds: &Dataset) -> Layout {
    let mut gen: HashMap<i64, i32> = ds.persons.iter().map(|p| (p.id, 0)).collect();

    // Итеративная релаксация поколений.
    for _ in 0..64 {
        let mut changed = false;
        for f in &ds.families {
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

    let max_gen = gen.values().copied().max().unwrap_or(0).max(0) as usize;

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

    // --- Юниты (супружеские кластеры) --------------------------------------
    let mut uf: HashMap<i64, i64> = ds.persons.iter().map(|p| (p.id, p.id)).collect();
    for f in &ds.families {
        if let (Some(h), Some(w)) = (f.husband, f.wife) {
            if uf.contains_key(&h) && uf.contains_key(&w) {
                union(&mut uf, h, w);
            }
        }
    }
    let mut roots: Vec<i64> = Vec::new();
    let mut seen: HashSet<i64> = HashSet::new();
    for p in &ds.persons {
        let r = find(&mut uf, p.id);
        if seen.insert(r) {
            roots.push(r);
        }
    }
    roots.sort_unstable();
    let unit_index: HashMap<i64, usize> = roots.iter().enumerate().map(|(i, r)| (*r, i)).collect();
    let n_units = roots.len();

    let mut members: Vec<Vec<i64>> = vec![Vec::new(); n_units];
    for p in &ds.persons {
        let r = find(&mut uf, p.id);
        members[unit_index[&r]].push(p.id);
    }
    // Внутри юнита: мужчина слева, затем женщина, затем остальные; по дате рождения/id.
    for m in members.iter_mut() {
        m.sort_by(|a, b| {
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
    let mut person_unit: HashMap<i64, usize> = HashMap::new();
    for (u, m) in members.iter().enumerate() {
        for id in m {
            person_unit.insert(*id, u);
        }
    }
    let unit_gen: Vec<i32> = members
        .iter()
        .map(|m| {
            m.iter()
                .filter_map(|id| gen.get(id).copied())
                .max()
                .unwrap_or(0)
        })
        .collect();

    // --- Иерархия юнитов ---------------------------------------------------
    let mut parent_unit: Vec<Option<usize>> = vec![None; n_units];
    for u in 0..n_units {
        'members: for id in &members[u] {
            let p = match by_id.get(id) {
                Some(p) => p,
                None => continue,
            };
            for cand in [p.father, p.mother].into_iter().flatten() {
                if let Some(&pu) = person_unit.get(&cand) {
                    if pu != u {
                        parent_unit[u] = Some(pu);
                        break 'members;
                    }
                }
            }
        }
    }
    let mut kids_of: Vec<Vec<usize>> = vec![Vec::new(); n_units];
    for (u, pu) in parent_unit.iter().enumerate() {
        if let Some(p) = pu {
            kids_of[*p].push(u);
        }
    }
    let unit_key = |u: usize| -> (i64, i64) {
        let b = members[u]
            .iter()
            .filter_map(|id| birth_rank.get(id).copied())
            .min()
            .unwrap_or(i64::MAX / 2);
        let id = members[u].iter().copied().min().unwrap_or(0);
        (b, id)
    };
    for kids in kids_of.iter_mut() {
        kids.sort_by_key(|&u| unit_key(u));
    }
    let mut forest_roots: Vec<usize> = (0..n_units)
        .filter(|u| parent_unit[*u].is_none())
        .collect();
    forest_roots.sort_by_key(|&u| unit_key(u));

    // --- Размещение --------------------------------------------------------
    let mut placer = Placer {
        members: &members,
        unit_gen: &unit_gen,
        kids_of: &kids_of,
        next_free: vec![0.0; max_gen + 1],
        x: vec![0.0; n_units],
        state: vec![0; n_units],
    };
    for &r in &forest_roots {
        placer.place(r);
    }
    // на случай циклов в данных — размещаем всё, что осталось
    for u in 0..n_units {
        if placer.state[u] == 0 {
            placer.place(u);
        }
    }

    // --- Персоны → координаты ----------------------------------------------
    let step_x = NODE_WIDTH + GAP_X;
    let step_y = NODE_HEIGHT + GAP_Y;
    let mut nodes = Vec::new();
    let mut max_right = 0.0f64;
    for (u, m) in members.iter().enumerate() {
        let g = unit_gen[u];
        for (i, id) in m.iter().enumerate() {
            let x = (placer.x[u] + i as f64) * step_x;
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

    // Фокус — персона с наибольшим числом потомков (чтобы экран открывался на «стволе»).
    let mut descendant_count: HashMap<i64, usize> = HashMap::new();
    for p in &ds.persons {
        // обход в ширину по детям
        let mut stack: Vec<i64> = p.children.clone();
        let mut visited: HashSet<i64> = HashSet::new();
        let mut count = 0usize;
        while let Some(cur) = stack.pop() {
            if !visited.insert(cur) {
                continue;
            }
            count += 1;
            if let Some(cp) = by_id.get(&cur) {
                for ch in &cp.children {
                    stack.push(*ch);
                }
            }
        }
        descendant_count.insert(p.id, count);
    }
    let focus = ds
        .persons
        .iter()
        .max_by(|a, b| {
            let ca = descendant_count.get(&a.id).copied().unwrap_or(0);
            let cb = descendant_count.get(&b.id).copied().unwrap_or(0);
            ca.cmp(&cb).then(b.id.cmp(&a.id))
        })
        .map(|p| p.id)
        .filter(|id| descendant_count.get(id).copied().unwrap_or(0) > 0)
        .or_else(|| ds.persons.first().map(|p| p.id));

    Layout {
        node_width: NODE_WIDTH,
        node_height: NODE_HEIGHT,
        width,
        height,
        nodes,
        focus,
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
        // супруги 1 и 2 рядом
        assert!((n[&1].x - n[&2].x).abs() <= step + 0.01);
        // супруги 7 и 3 рядом и на одном поколении
        assert_eq!(n[&7].generation, n[&3].generation);
        assert!((n[&7].x - n[&3].x).abs() <= step + 0.01);
        // дети 3,4 на поколении ниже родителей
        assert_eq!(n[&3].generation, 1);
        assert_eq!(n[&4].generation, 1);
        assert!(n[&3].y > n[&1].y);
    }

    #[test]
    fn children_are_compact_between_siblings() {
        // Родители 1+2; дети: 3 (в браке с 4), 5, 6.
        // Все дети должны идти подряд без огромных разрывов, а родители — под ними.
        let ds = dataset(
            vec![
                p(1, None, None),
                p(2, None, None),
                p(3, Some(1), Some(2)),
                p(4, None, None),
                p(5, Some(1), Some(2)),
                p(6, Some(1), Some(2)),
            ],
            vec![
                Family {
                    id: 1,
                    husband: Some(1),
                    wife: Some(2),
                    children: vec![3, 5, 6],
                    marriage: None,
                },
                Family {
                    id: 2,
                    husband: Some(4),
                    wife: Some(3),
                    children: vec![],
                    marriage: None,
                },
            ],
        );
        let layout = build_layout(&ds);
        let n: HashMap<i64, &LaidOutNode> = layout.nodes.iter().map(|x| (x.id, x)).collect();
        let step = NODE_WIDTH + GAP_X;
        let idx = |id: i64| n[&id].x / step;
        let mut children = vec![idx(3), idx(4), idx(5), idx(6)];
        children.sort_by(|a, b| a.partial_cmp(b).unwrap());
        for w in children.windows(2) {
            assert!(
                w[1] - w[0] <= 1.0 + 0.51,
                "gap between children: {:?}",
                children
            );
        }
        let parents_center = (n[&1].x + n[&2].x + NODE_WIDTH) / 2.0;
        let kids_center = (n[&3].x + n[&6].x + NODE_WIDTH) / 2.0;
        assert!((parents_center - kids_center).abs() < 3.0 * step);
    }
}
