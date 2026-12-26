// Server half of the multiplayer example: a Script in ServerScriptService. Never trust the
// client; here the requested reward is clamped before it is granted.
#include <Purna.hpp>
#include <algorithm>

void Start() {
    auto remote = purna::game().GetService("ReplicatedStorage").FindFirstChild("Collect");
    remote.Connect("OnServerEvent", [=](const Args& args) {
        // The first argument is the sending player, filled in by the server.
        auto player = args[0].As<Instance>();
        float asked = args.size() > 1 ? args[1].As<float>() : 0.0f;
        float granted = std::min(std::max(asked, 0.0f), 10.0f);
        remote.Call("FireClient", {Value(player), granted});
    });
}
