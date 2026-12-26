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
