#include "SpatialHash.h"
#include <algorithm>
#include <cassert>
#include <cmath>
#include <stdexcept>

// ─────────────────────────────────────────────────────────────────────────────
SpatialHash::SpatialHash(float cell_size_km)
    : cell_size_km_(cell_size_km)
{
    if (cell_size_km_ <= 0.0f)
        throw std::invalid_argument("SpatialHash: cell_size_km must be positive");

    // Pre-allocate buckets for ~10k objects with a low load factor
    id_to_object_.reserve(16384);
    grid_.reserve(8192);
}

// ─────────────────────────────────────────────────────────────────────────────
void SpatialHash::insert(const DebrisObject& obj)
{
    // Overwrite if same ID already exists
    auto [it, inserted] = id_to_object_.emplace(obj.id, obj);
    if (!inserted) {
        remove_from_grid(obj.id, it->second.position);
        it->second = obj;
    }
    grid_[world_to_cell(obj.position)].push_back(obj.id);
}

// ─────────────────────────────────────────────────────────────────────────────
void SpatialHash::update(const DebrisObject& obj)
{
    auto it = id_to_object_.find(obj.id);
    if (it == id_to_object_.end()) {
        insert(obj);
        return;
    }
    // Only rehash the grid if the cell changed (common in high-speed scenarios)
    CellKey old_cell = world_to_cell(it->second.position);
    CellKey new_cell = world_to_cell(obj.position);

    if (!(old_cell == new_cell)) {
        remove_from_grid(obj.id, it->second.position);
        grid_[new_cell].push_back(obj.id);
    }
    it->second = obj;
}

// ─────────────────────────────────────────────────────────────────────────────
void SpatialHash::remove(uint32_t id)
{
    auto it = id_to_object_.find(id);
    if (it == id_to_object_.end()) return;
    remove_from_grid(id, it->second.position);
    id_to_object_.erase(it);
}

// ─────────────────────────────────────────────────────────────────────────────
void SpatialHash::clear()
{
    id_to_object_.clear();
    grid_.clear();
}

// ─────────────────────────────────────────────────────────────────────────────
void SpatialHash::populate(const std::vector<DebrisObject>& objects)
{
    id_to_object_.reserve(id_to_object_.size() + objects.size());
    for (const auto& obj : objects)
        insert(obj);
}

// ─────────────────────────────────────────────────────────────────────────────
// QUERY: radius sphere
// Checks all cells whose AABB intersects the sphere AABB, then filters by
// actual distance. This avoids false negatives at cell boundaries.
// ─────────────────────────────────────────────────────────────────────────────
std::vector<const DebrisObject*> SpatialHash::query_radius(
    const glm::vec3& centre, float radius_km) const
{
    std::vector<const DebrisObject*> result;
    result.reserve(64);

    const float r2 = radius_km * radius_km;

    // Integer cell range of the bounding box
    int32_t steps = static_cast<int32_t>(std::ceil(radius_km / cell_size_km_));
    CellKey base = world_to_cell(centre);

    for (int32_t dz = -steps; dz <= steps; ++dz) {
        for (int32_t dy = -steps; dy <= steps; ++dy) {
            for (int32_t dx = -steps; dx <= steps; ++dx) {
                CellKey key{base.x + dx, base.y + dy, base.z + dz};
                auto cell_it = grid_.find(key);
                if (cell_it == grid_.end()) continue;

                for (uint32_t id : cell_it->second) {
                    const auto& obj = id_to_object_.at(id);
                    glm::vec3 delta = obj.position - centre;
                    float dist2 = glm::dot(delta, delta);
                    if (dist2 <= r2) {
                        result.push_back(&obj);
                    }
                }
            }
        }
    }
    return result;
}

// ─────────────────────────────────────────────────────────────────────────────
std::vector<const DebrisObject*> SpatialHash::query_cell(
    const glm::vec3& point) const
{
    std::vector<const DebrisObject*> result;
    auto it = grid_.find(world_to_cell(point));
    if (it == grid_.end()) return result;
    for (uint32_t id : it->second)
        result.push_back(&id_to_object_.at(id));
    return result;
}

// ─────────────────────────────────────────────────────────────────────────────
std::vector<const DebrisObject*> SpatialHash::nearest_n(
    const glm::vec3& centre, float search_radius_km, size_t n) const
{
    auto candidates = query_radius(centre, search_radius_km);

    // Partial sort — only the N closest matter
    if (candidates.size() > n) {
        std::partial_sort(
            candidates.begin(),
            candidates.begin() + static_cast<ptrdiff_t>(n),
            candidates.end(),
            [&](const DebrisObject* a, const DebrisObject* b) {
                return glm::length(a->position - centre)
                     < glm::length(b->position - centre);
            });
        candidates.resize(n);
    }
    return candidates;
}

// ─────────────────────────────────────────────────────────────────────────────
// PRIVATE: remove an id from its cell vector (O(k) where k = cell occupancy)
// ─────────────────────────────────────────────────────────────────────────────
void SpatialHash::remove_from_grid(uint32_t id, const glm::vec3& pos)
{
    CellKey key = world_to_cell(pos);
    auto cell_it = grid_.find(key);
    if (cell_it == grid_.end()) return;

    auto& vec = cell_it->second;
    vec.erase(std::remove(vec.begin(), vec.end(), id), vec.end());

    // Prune empty cells to keep memory compact
    if (vec.empty()) grid_.erase(cell_it);
}
