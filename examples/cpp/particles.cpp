// Fire, smoke, sparks and a pickup burst. Touch the gold coin to collect it.
#include <Purna.hpp>

static Instance Emitter(const char* name, Vector3 at) {
    auto base = Instance::New("Part", purna::workspace());
    base.Set("Name", std::string(name) + "Base");
    base.Set("Anchored", true);
    base.Set("CanCollide", false);
    base.Set("Position", at);
    base.Set("Size", Vector3(1, 0.2f, 1));
    auto e = Instance::New("ParticleEmitter", base);
    e.Set("Name", name);
    return e;
}

void Start() {
    auto fire = Emitter("Fire", Vector3(-9, 1, -10));
    fire.Set("Rate", 60);
    fire.Set("Lifetime", 0.9f);
    fire.Set("Speed", 4);
    fire.Set("SpreadAngle", 14);
    fire.Set("LightEmission", 1);
    fire.Set("SizeCurve", "0 1.2; 0.4 1; 1 0.1");
    fire.Set("TransparencyCurve", "0 0.2; 0.7 0.5; 1 1");
    fire.Set("ColorCurve", "0 1 0.9 0.3; 0.5 1 0.4 0.05; 1 0.5 0.05 0");

    auto smoke = Emitter("Smoke", Vector3(-3, 1, -10));
    smoke.Set("Rate", 14);
    smoke.Set("Lifetime", 3);
    smoke.Set("Speed", 2.5f);
    smoke.Set("SizeCurve", "0 0.5; 1 3");
    smoke.Set("TransparencyCurve", "0 0.5; 1 1");
    smoke.Set("Color", Color3(0.45f, 0.45f, 0.47f));

    auto sparks = Emitter("Sparks", Vector3(3, 1, -10));
    sparks.Set("Rate", 40);
    sparks.Set("Lifetime", 0.8f);
    sparks.Set("Speed", 14);
    sparks.Set("SpreadAngle", 60);
    sparks.Set("Acceleration", Vector3(0, -40, 0));  // gravity
    sparks.Set("LightEmission", 1);
    sparks.Set("SizeCurve", "0 0.3; 1 0.05");
    sparks.Set("Color", Color3(1, 0.75f, 0.2f));

    auto burst = Emitter("Pickup", Vector3(9, 2, -10));
    burst.Set("Rate", 0);
    burst.Set("Lifetime", 0.7f);
    burst.Set("Speed", 9);
    burst.Set("SpreadAngle", 180);
    burst.Set("LightEmission", 1);
    burst.Set("SizeCurve", "0 0.8; 1 0");
    burst.Set("Color", Color3(1, 0.9f, 0.35f));

    auto coin = Instance::New("Part", purna::workspace());
    coin.Set("Name", "Coin");
    coin.Set("Anchored", true);
    coin.Set("CanCollide", false);
    coin.Set("Position", Vector3(9, 2, -10));
    coin.Set("Size", Vector3(1.5f, 1.5f, 0.3f));
    coin.Set("Color", Color3(1, 0.8f, 0.1f));
    coin.Connect("Touched", [coin, burst](const Args&) {
        if (coin.Get<float>("Transparency") > 0) return;
        coin.Set("Transparency", 1);
        burst.Call("Emit", {40});
    });
}
