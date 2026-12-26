//! Text form of the blend layers and IK goals a rigged MeshPart carries
//! (`AnimationLayers`, `AnimationIK`), shared by the script host and the renderer.

#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub priority: f64,
    pub weight: f32,
    pub time: f32,
    pub clip: String,
}
/// One `priority<TAB>weight<TAB>time<TAB>clip` line per layer.
pub fn format_layers(layers: &[Layer]) -> String {
    layers
        .iter()
        .map(|l| format!("{}\t{}\t{}\t{}\n", l.priority, l.weight, l.time, l.clip))
        .collect()
}
pub fn parse_layers(text: &str) -> Vec<Layer> {
    text.lines()
        .filter_map(|line| {
            let mut f = line.splitn(4, '\t');
            let priority: f64 = f.next()?.parse().ok()?;
            let weight: f32 = f.next()?.parse().ok()?;
            let time: f32 = f.next()?.parse().ok()?;
            let clip = f.next()?.to_string();
            let finite = priority.is_finite() && weight.is_finite() && time.is_finite();
            finite.then_some(Layer {
                priority,
                weight: weight.clamp(0., 1.),
                time,
                clip,
            })
        })
        .take(16)
        .collect()
}
/// A two-bone chain ending at `bone` should reach `target` (world space).
#[derive(Clone, Debug, PartialEq)]
pub struct IkGoal {
    pub bone: String,
    pub target: [f32; 3],
    pub weight: f32,
}
/// The inverse of [`parse_ik`].
pub fn format_ik(goals: &[IkGoal]) -> String {
    goals
        .iter()
        .map(|g| {
            let [x, y, z] = g.target;
            format!("{}\t{x}\t{y}\t{z}\t{}\n", g.bone, g.weight)
        })
        .collect()
}
/// Layers for previewing `mix` of `other` over `base` at the same time. Empty when there is
/// nothing to blend, so the single-clip path stays in charge.
pub fn preview_blend(base: &str, other: &str, mix: f32, time: f32) -> Vec<Layer> {
    let mix = mix.clamp(0., 1.);
    if other.is_empty() || base.is_empty() || mix == 0. {
        return vec![];
    }
    [(base, 1. - mix), (other, mix)]
        .into_iter()
        .map(|(clip, weight)| Layer {
            priority: 0.,
            weight,
            time,
            clip: clip.to_string(),
        })
        .collect()
}
/// One `bone<TAB>x<TAB>y<TAB>z<TAB>weight` line per goal.
pub fn parse_ik(text: &str) -> Vec<IkGoal> {
    text.lines()
        .filter_map(|line| {
            let mut f = line.split('\t');
            let bone = f.next()?.to_string();
            let mut n = || f.next()?.parse::<f32>().ok().filter(|n| n.is_finite());
            let target = [n()?, n()?, n()?];
            let weight = n()?.clamp(0., 1.);
            Some(IkGoal {
                bone,
                target,
                weight,
            })
        })
        .take(8)
        .collect()
}
#[test]
fn layer_and_goal_text_round_trips() {
    let layers = vec![Layer {
        priority: 2.,
        weight: 0.25,
        time: 1.5,
        clip: "Run fast".into(),
    }];
    assert_eq!(parse_layers(&format_layers(&layers)), layers);
    let goals = parse_ik("Foot\t1\t2\t3\t0.5\nbroken\n");
    assert_eq!(goals.len(), 1);
    assert_eq!(goals[0].target, [1., 2., 3.]);
}

/// A lifetime curve written as `time value...; time value...`, for example
/// `0 1; 0.5 3; 1 0` (size) or `0 1 1 0; 1 1 0 0` (color). Returns the value at `u`,
/// linearly interpolated and held outside the keys, or `None` for an empty or invalid curve.
pub fn sample_curve<const N: usize>(text: &str, u: f32) -> Option<[f32; N]> {
    let mut previous: Option<(f32, [f32; N])> = None;
    for key in text.split(';').filter(|k| !k.trim().is_empty()).take(32) {
        let mut numbers = key.split_whitespace().map(|n| n.parse::<f32>().ok());
        let time = numbers.next()??;
        let mut value = [0.; N];
        for slot in &mut value {
            *slot = numbers.next()??;
        }
        if !time.is_finite() || value.iter().any(|v| !v.is_finite()) {
            return None;
        }
        if u <= time {
            return Some(match previous {
                Some((t, a)) if time > t => {
                    let k = (u - t) / (time - t);
                    std::array::from_fn(|i| a[i] + (value[i] - a[i]) * k)
                }
                _ => value,
            });
        }
        previous = Some((time, value));
    }
    previous.map(|p| p.1)
}
#[test]
fn curves_interpolate_and_clamp() {
    let size = "0 1; 0.5 3; 1 0";
    assert_eq!(sample_curve::<1>(size, 0.25), Some([2.]));
    assert_eq!(sample_curve::<1>(size, 2.), Some([0.]));
    assert_eq!(
        sample_curve::<3>("0 1 0 0; 1 0 0 1", 0.5),
        Some([0.5, 0., 0.5])
    );
    assert_eq!(sample_curve::<1>("", 0.5), None);
    assert_eq!(sample_curve::<1>("nonsense", 0.5), None);
}

#[test]
fn editor_preview_writes_blend_and_goal_text() {
    assert!(preview_blend("Walk", "", 0.5, 0.).is_empty());
    assert!(preview_blend("Walk", "Run", 0., 0.).is_empty());
    let layers = preview_blend("Walk", "Run", 0.25, 0.5);
    assert_eq!(parse_layers(&format_layers(&layers)), layers);
    assert_eq!((layers[0].weight, layers[1].weight), (0.75, 0.25));
    let text = format_ik(&[IkGoal {
        bone: "Foot".into(),
        target: [1., 2., 3.],
        weight: 0.5,
    }]);
    let goals = parse_ik(&text);
    assert_eq!((goals[0].target, goals[0].weight), ([1., 2., 3.], 0.5));
}
