use std::any::{Any, TypeId};
use std::cell::{Ref, RefCell, RefMut};
use std::collections::HashMap;
use std::marker::PhantomData;

// --- Entity Management ---
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Entity(u64);

// --- Component Storage ---
trait ComponentColumn {
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
    fn push_entity(&mut self, entity: Entity);
    fn len(&self) -> usize;
}

impl<T: 'static> ComponentColumn for RefCell<Vec<T>> {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn push_entity(&mut self, _entity: Entity) {
        // For generic implementation, we don't use entity here
        // The actual component data is pushed separately
    }

    fn len(&self) -> usize {
        self.borrow().len()
    }
}

// --- Archetype ---
struct Archetype {
    components: HashMap<TypeId, Box<dyn ComponentColumn>>,
    entities: Vec<Entity>,
}

impl Archetype {
    fn new() -> Self {
        Self {
            components: HashMap::new(),
            entities: Vec::new(),
        }
    }

    fn ensure_column_exists<T: 'static>(&mut self) {
        let type_id = TypeId::of::<T>();
        if !self.components.contains_key(&type_id) {
            self.components.insert(type_id, Box::new(RefCell::new(Vec::<T>::new())));
        }
    }
}

// --- Bundle Trait ---
pub trait Bundle {
    fn get_type_ids() -> Vec<TypeId>
    where
        Self: Sized;

    fn add_to_archetype(self, archetype: &mut Archetype, entity: Entity);
}

// Implement Bundle for tuples of components
impl<C1: 'static> Bundle for (C1,) {
    fn get_type_ids() -> Vec<TypeId> {
        let mut ids = vec![TypeId::of::<C1>()];
        ids.sort_unstable();
        ids
    }

    fn add_to_archetype(self, archetype: &mut Archetype, entity: Entity) {
        archetype.ensure_column_exists::<C1>();

        let column = archetype.components.get_mut(&TypeId::of::<C1>()).unwrap();
        let vec_cell = column.as_any_mut().downcast_mut::<RefCell<Vec<C1>>>().unwrap();
        vec_cell.borrow_mut().push(self.0);
        archetype.entities.push(entity);
    }
}

impl<C1: 'static, C2: 'static> Bundle for (C1, C2) {
    fn get_type_ids() -> Vec<TypeId> {
        let mut ids = vec![TypeId::of::<C1>(), TypeId::of::<C2>()];
        ids.sort_unstable();
        ids
    }

    fn add_to_archetype(self, archetype: &mut Archetype, entity: Entity) {
        archetype.ensure_column_exists::<C1>();
        archetype.ensure_column_exists::<C2>();

        // Add C1
        let col1 = archetype.components.get_mut(&TypeId::of::<C1>()).unwrap();
        let vec1 = col1.as_any_mut().downcast_mut::<RefCell<Vec<C1>>>().unwrap();
        vec1.borrow_mut().push(self.0);

        // Add C2
        let col2 = archetype.components.get_mut(&TypeId::of::<C2>()).unwrap();
        let vec2 = col2.as_any_mut().downcast_mut::<RefCell<Vec<C2>>>().unwrap();
        vec2.borrow_mut().push(self.1);

        archetype.entities.push(entity);
    }
}

impl<C1: 'static, C2: 'static, C3: 'static> Bundle for (C1, C2, C3) {
    fn get_type_ids() -> Vec<TypeId> {
        let mut ids = vec![TypeId::of::<C1>(), TypeId::of::<C2>(), TypeId::of::<C3>()];
        ids.sort_unstable();
        ids
    }

    fn add_to_archetype(self, archetype: &mut Archetype, entity: Entity) {
        archetype.ensure_column_exists::<C1>();
        archetype.ensure_column_exists::<C2>();
        archetype.ensure_column_exists::<C3>();

        // Add C1
        let col1 = archetype.components.get_mut(&TypeId::of::<C1>()).unwrap();
        let vec1 = col1.as_any_mut().downcast_mut::<RefCell<Vec<C1>>>().unwrap();
        vec1.borrow_mut().push(self.0);

        // Add C2
        let col2 = archetype.components.get_mut(&TypeId::of::<C2>()).unwrap();
        let vec2 = col2.as_any_mut().downcast_mut::<RefCell<Vec<C2>>>().unwrap();
        vec2.borrow_mut().push(self.1);

        // Add C3
        let col3 = archetype.components.get_mut(&TypeId::of::<C3>()).unwrap();
        let vec3 = col3.as_any_mut().downcast_mut::<RefCell<Vec<C3>>>().unwrap();
        vec3.borrow_mut().push(self.2);

        archetype.entities.push(entity);
    }
}

// --- The World ---
pub struct World {
    entities: Vec<Entity>,
    next_entity_id: u64,
    entity_locations: HashMap<Entity, usize>,
    archetypes: Vec<Archetype>,
    archetype_map: HashMap<Vec<TypeId>, usize>,
}

impl World {
    pub fn new() -> Self {
        Self {
            entities: Vec::new(),
            next_entity_id: 0,
            entity_locations: HashMap::new(),
            archetypes: Vec::new(),
            archetype_map: HashMap::new(),
        }
    }

    fn get_or_create_archetype(&mut self, component_ids: Vec<TypeId>) -> usize {
        if let Some(&index) = self.archetype_map.get(&component_ids) {
            return index;
        }

        let new_archetype = Archetype::new();
        let index = self.archetypes.len();
        self.archetypes.push(new_archetype);
        self.archetype_map.insert(component_ids, index);
        index
    }

    pub fn spawn<B: Bundle>(&mut self, bundle: B) -> Entity {
        let entity = Entity(self.next_entity_id);
        self.next_entity_id += 1;
        self.entities.push(entity);

        let component_ids = B::get_type_ids();
        let archetype_index = self.get_or_create_archetype(component_ids);
        let archetype = &mut self.archetypes[archetype_index];

        bundle.add_to_archetype(archetype, entity);
        self.entity_locations.insert(entity, archetype_index);

        entity
    }

    // System function for running queries
    pub fn run_system<C1: 'static, C2: 'static>(&self, mut f: impl FnMut(&C1, &C2)) {
        let query_ids = {
            let mut ids = vec![TypeId::of::<C1>(), TypeId::of::<C2>()];
            ids.sort_unstable();
            ids
        };

        for archetype in &self.archetypes {
            if query_ids.iter().all(|id| archetype.components.contains_key(id)) {
                let c1_col = archetype.components.get(&TypeId::of::<C1>()).unwrap();
                let c1_vec = c1_col.as_any().downcast_ref::<RefCell<Vec<C1>>>().unwrap().borrow();

                let c2_col = archetype.components.get(&TypeId::of::<C2>()).unwrap();
                let c2_vec = c2_col.as_any().downcast_ref::<RefCell<Vec<C2>>>().unwrap().borrow();

                for i in 0..archetype.entities.len() {
                    f(&c1_vec[i], &c2_vec[i]);
                }
            }
        }
    }

    // System function with mutable access
    pub fn run_system_mut<C1: 'static, C2: 'static>(&self, mut f: impl FnMut(&mut C1, &C2)) {
        let query_ids = {
            let mut ids = vec![TypeId::of::<C1>(), TypeId::of::<C2>()];
            ids.sort_unstable();
            ids
        };

        for archetype in &self.archetypes {
            if query_ids.iter().all(|id| archetype.components.contains_key(id)) {
                let c1_col = archetype.components.get(&TypeId::of::<C1>()).unwrap();
                let mut c1_vec = c1_col.as_any().downcast_ref::<RefCell<Vec<C1>>>().unwrap().borrow_mut();

                let c2_col = archetype.components.get(&TypeId::of::<C2>()).unwrap();
                let c2_vec = c2_col.as_any().downcast_ref::<RefCell<Vec<C2>>>().unwrap().borrow();

                for i in 0..archetype.entities.len() {
                    f(&mut c1_vec[i], &c2_vec[i]);
                }
            }
        }
    }
}

// --- Define Components ---
#[derive(Debug, Clone, Copy)]
pub struct Position {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct Velocity {
    pub vx: f32,
    pub vy: f32,
}

// Tag component for things that should be rendered
#[derive(Debug, Clone, Copy)]
pub struct Renderable;

// --- Main application ---
fn main() {
    let mut world = World::new();

    // Spawn some entities with different component combinations
    world.spawn((
        Position { x: 0.0, y: 0.0 },
        Velocity { vx: 10.0, vy: 5.0 },
        Renderable,
    ));

    world.spawn((
        Position { x: 50.0, y: -20.0 },
        Velocity { vx: -5.0, vy: 15.0 },
    ));

    world.spawn((
        Position { x: 100.0, y: 100.0 },
        Renderable,
    ));

    // Game loop simulation
    for frame in 0..5 {
        println!("--- Frame {} ---", frame);

        // Physics system: update positions based on velocity
        world.run_system_mut(|pos: &mut Position, vel: &Velocity| {
            pos.x += vel.vx * 0.1;
            pos.y += vel.vy * 0.1;
        });

        // Render system: display entities with Position and Renderable
        println!("Rendering:");
        world.run_system(|pos: &Position, _: &Renderable| {
            println!("  Entity at ({:.1}, {:.1})", pos.x, pos.y);
        });

        println!();
    }

    // Demonstrate query flexibility
    println!("=== Final State ===");
    println!("Entities with Position and Velocity:");
    world.run_system(|pos: &Position, vel: &Velocity| {
        println!("  At ({:.1}, {:.1}) moving ({:.1}, {:.1})", pos.x, pos.y, vel.vx, vel.vy);
    });

    println!("\nEntities with Position and Renderable:");
    world.run_system(|pos: &Position, _: &Renderable| {
        println!("  At ({:.1}, {:.1})", pos.x, pos.y);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_entity_creation() {
        let mut world = World::new();
        let entity = world.spawn((Position { x: 1.0, y: 2.0 },));
        assert_eq!(entity.0, 0);

        let entity2 = world.spawn((Position { x: 3.0, y: 4.0 }, Velocity { vx: 1.0, vy: 1.0 }));
        assert_eq!(entity2.0, 1);
    }

    #[test]
    fn test_system_execution() {
        let mut world = World::new();
        world.spawn((Position { x: 0.0, y: 0.0 }, Velocity { vx: 1.0, vy: 1.0 }));

        let mut count = 0;
        world.run_system(|pos: &Position, vel: &Velocity| {
            count += 1;
            assert_eq!(pos.x, 0.0);
            assert_eq!(vel.vx, 1.0);
        });

        assert_eq!(count, 1);
    }
}
