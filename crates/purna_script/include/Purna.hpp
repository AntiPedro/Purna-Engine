// Purna Engine: editor/IntelliSense declarations for C++ game scripts.
// Purna does not compile scripts with a C++ compiler: it parses the C++17 subset documented in
// docs/CPP.md and runs it on the engine VM. This header only teaches your IDE the common API, so
// it declares a subset and is not used by the engine.
#pragma once
#include <cmath>
#include <functional>
#include <iostream>
#include <map>
#include <string>
#include <vector>

struct Vector3 {
    float X = 0, Y = 0, Z = 0;
    Vector3() = default;
    Vector3(float x, float y, float z) : X(x), Y(y), Z(z) {}
    static Vector3 zero, one;
    float Magnitude() const;
    Vector3 Unit() const;
    float Dot(const Vector3&) const;
    Vector3 Cross(const Vector3&) const;
    Vector3 Lerp(const Vector3&, float t) const;
    Vector3 operator+(const Vector3&) const;
    Vector3 operator-(const Vector3&) const;
    Vector3 operator*(float) const;
};
struct Color3 : Vector3 {
    using Vector3::Vector3;
    static Color3 fromRGB(int r, int g, int b);
};
template <class... A> struct Signal {
    struct Connection { void Disconnect(); };
    Connection Connect(std::function<void(A...)>);
    Connection Once(std::function<void(A...)>);
    void Wait();
};
struct Instance {
    std::string Name, ClassName;
    Instance* Parent = nullptr;
    Vector3 Position, Size, Rotation;
    Vector3 Color;
    float Transparency = 0;
    bool Anchored = false, CanCollide = true, Enabled = true, Playing = false, Looped = false;
    float Volume = 0.5f, TimePosition = 0, TimeLength = 0, Rate = 20;
    Signal<Instance*> Touched, Played, Ended;
    static Instance* new_(const char* className, Instance* parent = nullptr);  // Instance::new(...)
    Instance* FindFirstChild(const std::string& name);
    std::vector<Instance*> GetChildren();
    Instance* Clone();
    void Destroy();
    bool IsA(const std::string& className);
    void Play(); void Pause(); void Resume(); void Stop();   // Sound
    void Emit(int count); void Clear();                        // ParticleEmitter
    Instance* LoadAnimation(Instance* animation);              // Animator / Humanoid
};
extern Instance* game;
extern Instance* workspace;
namespace task {
double wait(double seconds = 0);
}
