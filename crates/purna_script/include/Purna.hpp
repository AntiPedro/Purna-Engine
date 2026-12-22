#pragma once
// Purna Engine Studio — Official C++ Game Scripting SDK Header
#include <algorithm>
#include <cmath>
#include <functional>
#include <initializer_list>
#include <iostream>
#include <string>
#include <unordered_map>
#include <vector>

namespace Purna {

struct Vector3 {
    float X = 0, Y = 0, Z = 0;
    constexpr Vector3() = default;
    constexpr Vector3(float x, float y, float z) : X(x), Y(y), Z(z) {}
    static constexpr Vector3 New(float x = 0, float y = 0, float z = 0) { return {x, y, z}; }
    static constexpr Vector3 Zero() { return {0, 0, 0}; }
    static constexpr Vector3 One() { return {1, 1, 1}; }
    static constexpr Vector3 XAxis() { return {1, 0, 0}; }
    static constexpr Vector3 YAxis() { return {0, 1, 0}; }
    static constexpr Vector3 ZAxis() { return {0, 0, 1}; }
    static float Magnitude(const Vector3& v) { return std::sqrt(v.X*v.X + v.Y*v.Y + v.Z*v.Z); }
    static Vector3 Normalize(const Vector3& v) {
        float m = Magnitude(v);
        return m > 0.f ? Vector3{v.X/m, v.Y/m, v.Z/m} : Vector3{};
    }
    Vector3 operator+(const Vector3& o) const { return {X + o.X, Y + o.Y, Z + o.Z}; }
    Vector3 operator-(const Vector3& o) const { return {X - o.X, Y - o.Y, Z - o.Z}; }
    Vector3 operator*(float s) const { return {X * s, Y * s, Z * s}; }
};

struct Color3 {
    float R = 1, G = 1, B = 1;
    constexpr Color3() = default;
    constexpr Color3(float r, float g, float b) : R(r), G(g), B(b) {}
    static constexpr Color3 New(float r = 0, float g = 0, float b = 0) { return {r, g, b}; }
    static constexpr Color3 FromRGB(int r, int g, int b) { return {r / 255.f, g / 255.f, b / 255.f}; }
};

struct CFrame {
    Vector3 Position;
    static CFrame New(float x = 0, float y = 0, float z = 0) { return {Vector3{x, y, z}}; }
    static CFrame New(const Vector3& p) { return {p}; }
    static CFrame Angles(float rx, float ry, float rz);
    static CFrame LookAt(const Vector3& eye, const Vector3& target);
    CFrame operator*(const CFrame& o) const;
    Vector3 operator*(const Vector3& v) const;
};

struct TweenInfo {
    float Time = 1.0f;
    static constexpr TweenInfo New(float t = 1.0f) { return {t}; }
};

namespace Enum {
    namespace Material {
        inline constexpr int Plastic = 0, Wood = 1, Metal = 2, Concrete = 3, Grass = 4, Glass = 5, Neon = 6, Brick = 7, Marble = 8;
    }
    namespace RaycastFilterType {
        inline constexpr int Exclude = 0, Include = 1;
    }
}

struct Connection { void Disconnect(); };

template <typename... Args>
struct Signal {
    Connection Connect(std::function<void(Args...)> cb);
    Connection Once(std::function<void(Args...)> cb);
};

struct Instance {
    std::string Name;
    std::string ClassName;
    Instance* Parent = nullptr;
    Vector3 Position, Rotation, Size;
    Color3 Color;
    double Transparency = 0.0;
    bool Visible = true;
    bool Anchored = false;
    bool CanCollide = true;
    bool Enabled = true;
    std::string Text;
    double Value = 0.0;
    int Material = 0;

    bool IsA(const std::string& className) const;
    Instance* FindFirstChild(const std::string& name, bool recursive = false) const;
    Instance* FindFirstChildOfClass(const std::string& className) const;
    Instance* WaitForChild(const std::string& name, double timeout = 1e9) const;
    std::vector<Instance*> GetChildren() const;
    std::vector<Instance*> GetDescendants() const;
    Instance* Clone();
    void Destroy();
    void AddTag(const std::string& tag);
    void RemoveTag(const std::string& tag);
    bool HasTag(const std::string& tag) const;

    // Audio, VFX, Animation & UI methods
    void Play();
    void Stop();
    void Pause();
    void Resume();
    void Emit(int count = 16);
    void Clear();
    Instance* LoadAnimation(Instance* animation);
    void FireServer();
    void FireAllClients();

    Signal<Instance*> Touched;
    Signal<Instance*> TouchEnded;
    Signal<Instance*> Triggered;
    Signal<Instance*> MouseClick;
    Signal<> MouseButton1Click;
    Signal<> Ended;
    Signal<> Changed;
    Signal<float> Heartbeat;
    Signal<float> RenderStepped;

    template <typename T = Instance>
    static T* New(const std::string& className, Instance* parent = nullptr);
    static Instance* New(const std::string& className, Instance* parent = nullptr);

    Instance* GetService(const std::string& serviceName);
    template <typename T> T* GetService();
    Instance* operator[](const std::string& childName);
};

using Dict = std::unordered_map<std::string, double>;

inline Instance* game = nullptr;
inline Instance* workspace = nullptr;
inline Instance* script = nullptr;

template <typename... Args> void print(Args&&...);
template <typename... Args> void warn(Args&&...);

namespace Task {
    void Wait(double seconds = 0.0);
    void Delay(double seconds, std::function<void()> fn);
    void Spawn(std::function<void()> fn);
}

} // namespace Purna
