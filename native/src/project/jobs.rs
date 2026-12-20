//! Keep the last accepted take stable across interruption and stale plans.
use super::{Plan, Project, R, Take, Value, json, takes};
use crate::compact::Progress;
use std::sync::Arc;
pub struct Job {
    pub id: String,
    pub progress: Arc<Progress>,
    worker: Option<std::thread::JoinHandle<R<Value>>>,
    result: Option<R<Value>>,
}
impl Job {
    pub fn start(project: Project, plan: Plan) -> R<Self> {
        let id = plan.id.clone();
        let progress = takes::progress(&project.root, &id)?;
        let task = progress.clone();
        let worker = std::thread::spawn(move || project.export(plan, task));
        Ok(Self {
            id,
            progress,
            worker: Some(worker),
            result: None,
        })
    }
    pub fn poll(&mut self) -> Option<R<Value>> {
        if self.worker.as_ref().is_some_and(|w| w.is_finished()) {
            self.result = Some(
                self.worker
                    .take()
                    .unwrap()
                    .join()
                    .unwrap_or_else(|_| Err("Arrêt du calcul.".into())),
            );
        }
        self.result.clone()
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        if let Some(worker) = self.worker.take() {
            if !worker.is_finished() {
                let _ = self.progress.cancel();
            }
            let _ = worker.join();
        }
    }
}
impl Project {
    fn export(&self, plan: Plan, progress: Arc<Progress>) -> R<Value> {
        let validate = || -> R<()> {
            if self.plan(plan.revision, plan.frame.clone())?.id != plan.id {
                return Err("Sources modifiées. Recalcule le plan.".into());
            }
            Ok(())
        };
        validate()?;
        let input = takes::Input {
            tools: self.tools.clone(),
            world: self.region(&plan.frame.dimension)?.into(),
            assets: self.binding.assets.clone().ok_or("Client absent.")?,
            packs: self.binding.packs.clone(),
            preset: plan.frame.preset.clone(),
            output: self.root.clone(),
            plan_id: plan.id.clone(),
        };
        let result = takes::run(input, progress)?;
        validate()?;
        let state = self.change(|s| {
            if s.revision != plan.revision || s.draft.as_ref() != Some(&plan.frame) {
                return Err("Nouveau cadrage. La référence est conservée.".into());
            }
            if !s.history.iter().any(|t| t.plan.id == plan.id) {
                if s.history.len() >= 512 {
                    return Err("Limite de 512 prises.".into());
                }
                s.history.push(Take {
                    plan: plan.clone(),
                    result: result.clone(),
                });
            }
            Ok(())
        })?;
        let number = state
            .history
            .iter()
            .position(|t| t.plan.id == plan.id)
            .unwrap()
            + 1;
        Ok(json!({"take":number,"output":result}))
    }
}
