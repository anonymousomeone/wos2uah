use glam::{Quat, Vec3};
use hecs::World;
use rapier3d::prelude::*;

use crate::graphics::Transform;

pub struct PhysicsEngine {
    pub gravity: Vec3,
    pub rigid_body_set: RigidBodySet,
    pub collider_set: ColliderSet,
    integration_parameters: IntegrationParameters,
    physics_pipeline: PhysicsPipeline,
    island_manager: IslandManager,
    broad_phase: DefaultBroadPhase,
    narrow_phase: NarrowPhase,
    impulse_joint_set: ImpulseJointSet,
    multibody_joint_set: MultibodyJointSet,
    ccd_solver: CCDSolver,
    physics_hooks: (),
    event_handler: (),
}

impl PhysicsEngine {
    pub fn new() -> PhysicsEngine {
        let rigid_body_set = RigidBodySet::new();
        let collider_set = ColliderSet::new();

        let gravity = Vec3::new(0.0, -9.81, 0.0);
        let integration_parameters = IntegrationParameters::default();
        let physics_pipeline = PhysicsPipeline::new();
        let island_manager = IslandManager::new();
        let broad_phase = BroadPhaseBvh::new();
        let narrow_phase = NarrowPhase::new();
        let impulse_joint_set = ImpulseJointSet::new();
        let multibody_joint_set = MultibodyJointSet::new();
        let ccd_solver = CCDSolver::new();
        let physics_hooks = ();
        let event_handler = ();

        PhysicsEngine {
            gravity,
            rigid_body_set,
            collider_set,
            integration_parameters,
            physics_pipeline,
            island_manager,
            broad_phase,
            narrow_phase,
            impulse_joint_set,
            multibody_joint_set,
            ccd_solver,
            physics_hooks,
            event_handler,
        }
    }

    pub fn step(&mut self, world: &mut World, dt: f32) {
        // todo: crap!!!
        let gravity = nalgebra::Vector3::new(self.gravity.x, self.gravity.y, self.gravity.z);

        self.integration_parameters.dt = dt;

        self.physics_pipeline.step(
            &gravity,
            &self.integration_parameters,
            &mut self.island_manager,
            &mut self.broad_phase,
            &mut self.narrow_phase,
            &mut self.rigid_body_set,
            &mut self.collider_set,
            &mut self.impulse_joint_set,
            &mut self.multibody_joint_set,
            &mut self.ccd_solver,
            &self.physics_hooks,
            &self.event_handler,
        );

        let objects = world.query_mut::<(&RigidBodyHandle, &mut Transform)>();
        
        for (_id, (handle, transform)) in objects {
            // world rigidbodies is expected to align with physics rigidbodies
            let entity = self.rigid_body_set.get(*handle).unwrap();
            
            let position = entity.position();
            let pos = position.translation;
            let rot = position.rotation;

            transform.position = Vec3::new(pos.x, pos.y, pos.z);
            transform.rotation = Quat::from_xyzw(rot.i, rot.j, rot.k, rot.w);
        }
    }

    pub fn add_rigidbody(&mut self, position: Vec3, orientation: Option<Quat>, collider: Collider, fixed: bool) -> RigidBodyHandle {
        let pos = nalgebra::Vector3::new(position.x, position.y, position.z);
        let (x, y, z) = orientation.unwrap_or_default().to_euler(glam::EulerRot::XYZ);
        let rot = nalgebra::Vector3::new(x, y, z);

        let builder;

        if fixed {
            builder = RigidBodyBuilder::fixed()
        } else {
            builder = RigidBodyBuilder::dynamic();
        }

        let rigid_body = builder
            .translation(pos)
            .rotation(rot)
            .build();
        
        let handle = self.rigid_body_set.insert(rigid_body);
        self.collider_set.insert_with_parent(collider, handle, &mut self.rigid_body_set);

        return handle;
    }

    pub fn remove_rigidbody(&mut self, handle: RigidBodyHandle) {
        self.rigid_body_set.remove(
            handle, 
            &mut self.island_manager, 
            &mut self.collider_set, 
            &mut self.impulse_joint_set, 
            &mut self.multibody_joint_set, 
            true
        );
    }

    pub fn rigidbodies(&self) -> impl Iterator<Item = (RigidBodyHandle, &RigidBody)> {
        return self.rigid_body_set.iter();
    }

    pub fn query_pipeline(&'_ self) -> QueryPipeline<'_> {
        return self.broad_phase.as_query_pipeline(
            self.narrow_phase.query_dispatcher(),
            &self.rigid_body_set,
            &self.collider_set,
            QueryFilter::new(),
        );
    }
}