//! Event materialization is independent of Rapier collision resolution.
use super::*;
/// Linear difference of two sorted, unique contact lists.
pub(super) fn new_pairs<'a>(
    current: &'a [Pair],
    mut previous: &'a [Pair],
) -> impl Iterator<Item = Pair> + 'a {
    current.iter().copied().filter(move |pair| {
        while previous.first().is_some_and(|p| p < pair) {
            previous = &previous[1..];
        }
        previous.first() != Some(pair)
    })
}

impl World {
    /// The runtime samples subscriptions before stepping. Direct users of
    /// World receive edge events by default. Rebuild the baseline before
    /// sync so enabling listeners cannot synthesize old Touched events.
    pub fn report_contacts(&mut self, enabled: bool) {
        if self.report_contacts == enabled {
            return;
        }
        self.report_contacts = enabled;
        self.contacts.clear();
        if enabled {
            let len = self.events.len();
            self.collect(&mut BTreeSet::new());
            self.events.truncate(len);
        }
    }
    pub(super) fn collect(&mut self, fractures: &mut BTreeSet<InstanceId>) {
        if !self.report_contacts && !self.ids.has_breakable() {
            return;
        }
        let current = &mut self.contact_scratch;
        current.clear();
        let mut record = |x, y| {
            let left = self.ids.contact(x)?;
            let right = self.ids.contact(y)?;
            let (a, b) = (left.id, right.id);
            if self.report_contacts && left.touch && right.touch {
                current.push((a.min(b), a.max(b)));
            }
            Some([(a, left.break_impulse), (b, right.break_impulse)])
        };
        for pair in self
            .sim
            .contact_pairs()
            .filter(|p| p.has_any_active_contact())
        {
            let Some(pair_data) = record(pair.collider1, pair.collider2) else {
                continue;
            };
            for (id, threshold) in pair_data {
                if threshold > 0. && pair.total_impulse_magnitude() >= threshold {
                    fractures.insert(id);
                }
            }
        }
        if !self.report_contacts {
            return;
        }
        for (a, _, b, _, hit) in self.sim.intersection_pairs() {
            if hit {
                let _ = record(a, b);
            }
        }
        current.sort_unstable();
        current.dedup();
        self.events
            .extend(new_pairs(current, &self.contacts).map(Touch::Touched));
        self.events
            .extend(new_pairs(&self.contacts, current).map(Touch::TouchEnded));
        std::mem::swap(&mut self.contacts, current);
    }
}
