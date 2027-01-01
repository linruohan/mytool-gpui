use super::*;

/// 重复按钮事件
#[derive(Clone)]
pub enum RecurrencyButtonEvent {
    /// 重复设置已变更
    RecurrencyChanged(DueDate),
    /// 清除重复设置
    Cleared,
}

/// 重复单位（用于自定义重复）
#[derive(Clone, PartialEq, Debug, Copy)]
pub enum RecurrencyUnit {
    Days,
    Weeks,
    Months,
    Years,
}

impl RecurrencyUnit {
    /// 将重复单位转换为 RecurrencyType
    pub fn to_recurrency_type(self) -> RecurrencyType {
        match self {
            Self::Days => RecurrencyType::EveryDay,
            Self::Weeks => RecurrencyType::EveryWeek,
            Self::Months => RecurrencyType::EveryMonth,
            Self::Years => RecurrencyType::EveryYear,
        }
    }

    /// 从 RecurrencyType 转换为重复单位
    pub fn from_recurrency_type(recurrency_type: &RecurrencyType) -> Self {
        match recurrency_type {
            RecurrencyType::EveryDay => Self::Days,
            RecurrencyType::EveryWeek => Self::Weeks,
            RecurrencyType::EveryMonth => Self::Months,
            RecurrencyType::EveryYear => Self::Years,
            RecurrencyType::NONE => Self::Days,
            _ => Self::Days,
        }
    }

    /// 获取显示标签
    pub fn to_label(self) -> String {
        match self {
            Self::Days => t!("todo.recur.days").to_string(),
            Self::Weeks => t!("todo.recur.weeks").to_string(),
            Self::Months => t!("todo.recur.months").to_string(),
            Self::Years => t!("todo.recur.years").to_string(),
        }
    }

    pub(super) fn all() -> [Self; 4] {
        [Self::Days, Self::Weeks, Self::Months, Self::Years]
    }

    pub(super) fn index(self) -> usize {
        Self::all().iter().position(|&unit| unit == self).unwrap_or(0)
    }
}

/// 重复截止类型
#[derive(Clone, PartialEq, Debug, Copy)]
pub enum RecurrencyEndOption {
    Never,
    OnDate,
    After,
}

impl RecurrencyEndOption {
    pub(super) fn all() -> [Self; 3] {
        [Self::Never, Self::OnDate, Self::After]
    }

    pub(super) fn to_label(self) -> String {
        match self {
            Self::Never => t!("todo.recur.never").to_string(),
            Self::OnDate => t!("todo.recur.on_date").to_string(),
            Self::After => t!("todo.recur.after").to_string(),
        }
    }

    pub(super) fn index(self) -> usize {
        Self::all().iter().position(|&option| option == self).unwrap_or(0)
    }
}

/// 重复类型选项（Radio 单选按钮项）
#[derive(Clone, PartialEq, Debug, Copy)]
pub enum RecurrencyPreset {
    Daily,
    Weekdays,
    Weekends,
    Weekly,
    Monthly,
    Yearly,
    Custom,
}

impl RecurrencyPreset {
    /// 获取显示标签
    pub fn to_label(self) -> String {
        match self {
            Self::Daily => t!("todo.recur.daily").to_string(),
            Self::Weekdays => t!("todo.recur.weekdays").to_string(),
            Self::Weekends => t!("todo.recur.weekends").to_string(),
            Self::Weekly => t!("todo.recur.weekly").to_string(),
            Self::Monthly => t!("todo.recur.monthly").to_string(),
            Self::Yearly => t!("todo.recur.yearly").to_string(),
            Self::Custom => t!("todo.recur.custom").to_string(),
        }
    }

    /// 转换为 RecurrencyType 和 weeks
    pub fn to_recurrency(self) -> (RecurrencyType, Option<&'static str>) {
        match self {
            Self::Daily => (RecurrencyType::EveryDay, None),
            Self::Weekdays => (RecurrencyType::EveryWeek, Some("1,2,3,4,5")),
            Self::Weekends => (RecurrencyType::EveryWeek, Some("0,6")),
            Self::Weekly => (RecurrencyType::EveryWeek, None),
            Self::Monthly => (RecurrencyType::EveryMonth, None),
            Self::Yearly => (RecurrencyType::EveryYear, None),
            Self::Custom => (RecurrencyType::NONE, None),
        }
    }

    /// 从 RecurrencyType 创建
    pub fn from_recurrency_type(recurrency_type: &RecurrencyType, weeks: Option<&str>) -> Self {
        match recurrency_type {
            RecurrencyType::EveryDay => Self::Daily,
            RecurrencyType::EveryWeek => match weeks {
                Some("1,2,3,4,5") => Self::Weekdays,
                Some("0,6") => Self::Weekends,
                _ => Self::Weekly,
            },
            RecurrencyType::EveryMonth => Self::Monthly,
            RecurrencyType::EveryYear => Self::Yearly,
            RecurrencyType::NONE => Self::Custom,
            _ => Self::Daily,
        }
    }

    /// 所有预设选项及其索引
    pub fn all_presets() -> Vec<Self> {
        vec![
            Self::Daily,
            Self::Weekdays,
            Self::Weekends,
            Self::Weekly,
            Self::Monthly,
            Self::Yearly,
            Self::Custom,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_have_unique_labels_and_indices() {
        let units = RecurrencyUnit::all();
        for (i, unit) in units.iter().enumerate() {
            assert!(!unit.to_label().trim().is_empty());
            assert_eq!(unit.index(), i);
        }
        assert_eq!(units.len(), 4);
    }

    #[test]
    fn presets_cover_all_options() {
        let presets = RecurrencyPreset::all_presets();
        assert!(!presets.is_empty());
        for preset in presets {
            assert!(!preset.to_label().trim().is_empty());
        }
    }
}
