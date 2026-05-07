#pragma once

#include <glm/glm.hpp>
#include <unordered_map>
#include <vector>
#include <cstdint>
#include <functional>
#include <span>

// ─────────────────────────────────────────────────────────────────────────────
// Debris Entity (POD — fits in a cache line)
// ─────────────────────────────────────────────────────────────────────────────
struct DebrisObject {
    uint32_t  id;               // Unique NORAD-style catalog ID
    glm::vec3 position;         // km, ECI frame
    glm::vec3 velocity;         // km/s
    float     radius_m;         // Physical radius (metres)
    float     mass_kg;          // Used for kinetic energy calc
    float     uncertainty_1sig; // 1-sigma positional uncertainty (km)
};

// ─────────────────────────────────────────────────────────────────────────────
// Cell key: packed 21-bit x/y/z into a 64-bit word (handles ±1M km grid)
// ─────────────────────────────────────────────────────────────────────────────
struct CellKey {
    int32_t x, y, z;
    bool operator==(const CellKey& o) const noexcept {
        return x == o.x && y == o.y && z == o.z;
    }
};

struct CellKeyHash {
    // Knuth-style multiplicative hash — fast and well-distributed for integer grids
    std::size_t operator()(const CellKey& k) const noexcept {
        std::size_t seed = 0;
        auto mix = [&](int32_t v) {
            seed ^= static_cast<std::size_t>(v) + 0x9e3779b97f4a7c15ULL
                    + (seed << 6) + (seed >> 2);
        };
        mix(k.x); mix(k.y); mix(k.z);
        return seed;
    }
};

// ─────────────────────────────────────────────────────────────────────────────
//  SpatialHash — O(1) insert/remove, O(1) cell lookup
//
//  cell_size_km controls the granularity. Smaller = fewer false positives
//  in radius queries but more cells to check. 10 km is a good default for LEO.
// ─────────────────────────────────────────────────────────────────────────────
class SpatialHash {
public:
    explicit SpatialHash(float cell_size_km = 10.0f);

    // ── Mutation ────────────────────────────────────────────────────────────
    void insert(const DebrisObject& obj);
    void update(const DebrisObject& obj); // remove old cell, insert new
    void remove(uint32_t id);
    void clear();

    // Batch insert — preferred for initial population (avoids repeated hashing)
    void populate(const std::vector<DebrisObject>& objects);

    // ── Query ────────────────────────────────────────────────────────────────

    // All debris whose cell overlaps the sphere (centre, radius_km)
    std::vector<const DebrisObject*> query_radius(
        const glm::vec3& centre, float radius_km) const;

    // Debris in exactly the cell containing 'point'
    std::vector<const DebrisObject*> query_cell(const glm::vec3& point) const;

    // Nearest N neighbours (brute over candidate set — fast enough post-query)
    std::vector<const DebrisObject*> nearest_n(
        const glm::vec3& centre, float search_radius_km, size_t n) const;

    // ── Stats ─────────────────────────────────────────────────────────────────
    size_t object_count() const noexcept { return id_to_object_.size(); }
    size_t cell_count()   const noexcept { return grid_.size(); }
    float  cell_size()    const noexcept { return cell_size_km_; }

private:
    float cell_size_km_;

    // Primary storage: id → object
    std::unordered_map<uint32_t, DebrisObject> id_to_object_;

    // Grid: cell → list of IDs
    std::unordered_map<CellKey, std::vector<uint32_t>, CellKeyHash> grid_;

    // Helper: world position → grid cell
    CellKey world_to_cell(const glm::vec3& pos) const noexcept {
        return {
            static_cast<int32_t>(std::floor(pos.x / cell_size_km_)),
            static_cast<int32_t>(std::floor(pos.y / cell_size_km_)),
            static_cast<int32_t>(std::floor(pos.z / cell_size_km_))
        };
    }

    void remove_from_grid(uint32_t id, const glm::vec3& pos);
};
