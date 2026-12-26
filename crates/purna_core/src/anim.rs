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
