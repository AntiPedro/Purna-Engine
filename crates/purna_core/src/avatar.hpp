#include <Purna.hpp>
#include <algorithm>
// C++ character pose, relative to each joint's parent.
// `drop` lowers the pelvis; `bend_*` shortens a leg so the foot can rest on higher ground.
inline void Pose(Instance body, float swing, float lift, float drop = 0, float bend_left = 0,
                 float bend_right = 0) {
    auto joint = [&](std::string name, std::string parent, Vector3 offset, float angle = 0) {
        auto part = body.FindFirstChild(name);
        auto base = body.FindFirstChild(parent);
        if (part && base)
            part["CFrame"] =
                base.Get<CFrame>("CFrame") * CFrame(offset) * CFrame::Angles(angle, 0, 0);
    };
    joint("LowerTorso", "HumanoidRootPart", {0, -.12f - drop, 0});
    joint("UpperTorso", "LowerTorso", {0, .69f, 0});
    joint("Head", "UpperTorso", {0, .95f, 0});
    for (float x : {-1.f, 1.f}) {
        std::string side = x < 0 ? "Left" : "Right";
        auto arm = side + "UpperArm", leg = side + "UpperLeg";
        joint(arm, "UpperTorso", {x, .1f, 0}, lift - x * swing);
        joint(side + "LowerArm", arm, {0, -.6f, 0});
        joint(side + "Hand", side + "LowerArm", {0, -.42f, 0});
        float bend = x < 0 ? bend_left : bend_right;
        joint(leg, "LowerTorso", {x * .38f, -.62f, 0}, x * swing + bend);
        joint(side + "LowerLeg", leg, {0, -.68f, 0}, -2 * bend);
        joint(side + "Foot", side + "LowerLeg", {0, -.44f, -.12f}, bend);
    }
}

// Ground height under each foot, relative to the sole of a character standing on flat ground.
inline float FootHeight(Instance body, Instance root, float x) {
    CFrame frame = root.Get<CFrame>("CFrame");
    Vector3 foot = frame * Vector3(x * .38f, 0, -.12f);
    purna::RaycastParams params;
    params.AddToFilter(body);
    auto hit = purna::workspace().Call("Raycast", {foot, Vector3(0, -3.5f, 0), params});
    if (hit.IsNil()) return 0;
    float sole = foot.y - root.Get<Vector3>("Size").y * .5f;
    return hit.As<Instance>().Get<Vector3>("Position").y - sole;
}
// Leg bend (radians) that shortens a two-segment leg of length 1.33 by `rise`.
inline float LegBend(float rise) {
    return std::acos(1 - std::min(std::max(rise, 0.f), .7f) / 1.33f);
}
