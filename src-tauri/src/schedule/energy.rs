//! 能量模型

/// 能量等级
pub enum EnergyLevel {
    Low,
    Medium,
    High,
}

/// 能量模型
pub struct EnergyModel;

impl EnergyModel {
    /// 根据时间预测能量等级
    pub fn predict_energy(hour: u32) -> EnergyLevel {
        match hour {
            9..=11 => EnergyLevel::High,
            14..=16 => EnergyLevel::Medium,
            _ => EnergyLevel::Low,
        }
    }
}

