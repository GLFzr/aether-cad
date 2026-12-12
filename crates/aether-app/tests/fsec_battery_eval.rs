//! FSEC 128S1P 电池包验收测试 —— 「零宽松」断言电池。
//!
//! 本文件中每条断言的依据只有两种：**当前设计的精确实测基线**，或**设计/契约判据本身**。
//! 不存在 `total_pack_instances >= 770` 这类把精确值放宽成下界的写法；断言失败信息统一打印
//! 「实测值 + 期望值 + 件号/实例名」。
//!
//! 已锁定的基线（`cargo run -p aether-app -- --build-fsec-battery` 可重测）：
//! * 实例 **861** / master **63**（exact **63** + faceted **0**，`BOX-VLV-01` 已按 T13 改为精确圆柱/圆台
//!   堆叠，全库不再有任何 FACETED_BREP 退化）/ BOM 行 46 / PMI 件 6
//!   （T12 增量：+2 实例 / +1 master / +1 BOM 行 = `HV-CON-BSH-01` 高压连接器对中衬套，2 个实例）
//! * 包络 **[869.2, 322.0, 254.0] mm**，模块包络 [162.3, 131.0, 198.0] mm
//! * BOM 质量 **71.2040 kg**（契约 DEC-04 `mass_budget_kg` = 71.8 ± 1.5 kg = **[70.3, 73.3] kg**；
//!   T14 基线同步：常量从手册旧口径 69.9 对齐到 DEC-04 的 71.8，容差 ±1.5 不变）
//! * **T14 质量模型（DEC-05）**：34 个先前漂移件全部收敛 —— 自制件（箱体板件/端板/支架/冷板基座）
//!   用真实材料密度且 BOM 登记 = 实测几何质量；外购/简化代理件（线束/NTC/标签/密封条/阀内件/
//!   标准件/高压铜排代理）为质量等效实体（`mass_model = "mass_equivalent"` +
//!   `vendor_mass_kg`）。活跃件几何 vs BOM 偏差 **0 件 >3%**，整包 `total_geom_mass_kg` ≈ BOM 质量。
//! * `CFG_Assembly` 硬干涉 **0**；`CFG_Design` 32 个预期导热垫干涉、0 个意外干涉
//! * 电气拓扑 8 链 × 16 芯：短路 / 漏接 / 度数错误 / 未焊汇流排 **全 0**
//! * 风道与密封：2 个直视进风口、8 个已封堵壁孔、2 个 O 型圈落座、密封带闭合、翅片基板接触
//! * 翅片换热面积 **0.571457 m²**（设计带 0.50–0.60 m²）；`THM-FAN-01` Z_max **251.0 ≤ 254.0 mm**
//!
//! **L3 五维门禁已于 2026-12-11 全部达成并激活为硬断言**（原 `#[ignore]` 已摘除）：
//! * `anti_float_report`：floating **0**（96→70 marginal 为正常间隙配合，判据只对 >0.2 mm 记 floating）
//! * `electrical_clearance_report`：violations **0**，裸导体最小间隙 24.75 mm ≥ 12 mm
//! * 整包 `measured_z_max_mm` = **254.000 mm ≤ 254.0**，超界实例 **0**（沉头 M6 + 泄压阀沉入）

// The FSEC deliverable is pinned to the product (OCCT) build: its exact numbers come from
#![cfg(feature = "occt")]

use aether_app::fsec_battery::{build_and_export_fsec_battery, FsecBatterySpec, FsecBuildReport, FsecPartRecord};
use aether_app::fsec_battery_5d::{
    IntakeSightStatus, OpeningSealStatus, OringSeatStatus, SealBandStatus, SupportVerdict,
};
use aether_kernel::exact_tessellator::tessellate_exact_brep_to_solid;
use aether_kernel::step_io::census_step_pmi;
use aether_kernel::step_parser::StepPart21Parser;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// 临时导出目录，Drop 时清理（断言 panic 展开时同样生效，不留下脏目录）。
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        Self(std::env::temp_dir().join(format!("aether_fsec_{tag}_{nanos}")))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// 每个测试独立构建一次完整电池包（实测 ~12 s），失败信息带出底层错误。
fn build_pack(tag: &str) -> (TempDir, FsecBuildReport) {
    let dir = TempDir::new(tag);
    let rep =
        build_and_export_fsec_battery(&dir.0).unwrap_or_else(|err| panic!("FSEC battery pack build failed: {err}"));
    (dir, rep)
}

fn find_part<'a>(rep: &'a FsecBuildReport, part_number: &str) -> &'a FsecPartRecord {
    rep.parts
        .iter()
        .find(|p| p.part_number == part_number)
        .unwrap_or_else(|| panic!("part '{part_number}' missing from the export report"))
}

fn gap_text(gap: Option<f64>) -> String {
    match gap {
        Some(v) => format!("{v:.4} mm"),
        None => "unknown".to_string(),
    }
}

#[test]
fn fsec_spec_validation_enforces_ev_rules_and_clearances() {
    let valid = FsecBatterySpec::default();
    assert!(valid.validate().is_ok());

    let mut bad_floor = valid;
    bad_floor.floor_thickness_mm = 2.5;
    assert!(bad_floor.validate().is_err());

    let mut bad_clr = valid;
    bad_clr.hv_cable_clr_mm = 30.0; // < 6D = 72 mm
    assert!(bad_clr.validate().is_err());

    let mut bad_bms = valid;
    bad_bms.side_channel_y_mm = 12.0; // < 15 mm BMS slave + margin
    assert!(bad_bms.validate().is_err());
}

#[test]
fn fsec_128s1p_battery_pack_step_and_engineering_audit_pass() {
    let (out_dir, rep) = build_pack("pack");

    // ------------------------------------------------------------------
    // 1. 导出清单：精确计数 + 精确/退化表示必须逐件对账
    // ------------------------------------------------------------------
    let non_watertight: Vec<&str> = rep
        .parts
        .iter()
        .filter(|p| !p.is_watertight)
        .map(|p| p.part_number.as_str())
        .collect();
    assert!(
        rep.all_watertight && non_watertight.is_empty(),
        "all_watertight = {}（期望 true）；非水密件号 = {non_watertight:?}",
        rep.all_watertight
    );
    assert_eq!(
        rep.parts.len(),
        rep.unique_master_steps,
        "report.parts 行数 = {}（期望等于 unique_master_steps {}，每个 master 必须有一条记录）",
        rep.parts.len(),
        rep.unique_master_steps
    );
    assert_eq!(
        rep.total_pack_instances, 861,
        "total_pack_instances = {}（期望精确 861 个物理实例；当前 master = {}）",
        rep.total_pack_instances, rep.unique_master_steps
    );
    assert_eq!(
        rep.unique_master_steps, 63,
        "unique_master_steps = {}（期望精确 63 个 STEP master，含 LOD/Config/紧固件/标签变体）",
        rep.unique_master_steps
    );
    assert_eq!(
        rep.exact_brep_masters, 63,
        "exact_brep_masters = {}（期望精确 63：T13 把 BOX-VLV-01 从 40 段回转网格改为精确圆柱/圆台堆叠后，全部 master 均为精确 B-Rep）",
        rep.exact_brep_masters
    );
    assert_eq!(
        rep.faceted_brep_masters, 0,
        "faceted_brep_masters = {}（期望精确 0：T13 后不再有任何 FACETED_BREP 退化件）",
        rep.faceted_brep_masters
    );
    assert_eq!(
        rep.exact_brep_masters + rep.faceted_brep_masters,
        rep.unique_master_steps,
        "exact {} + faceted {} = {} 必须等于 master 总数 {}（不允许存在未分类的表示）",
        rep.exact_brep_masters,
        rep.faceted_brep_masters,
        rep.exact_brep_masters + rep.faceted_brep_masters,
        rep.unique_master_steps
    );
    let faceted_masters: Vec<(&str, &str)> = rep
        .parts
        .iter()
        .filter(|p| p.step_repr_kind == "FACETED_BREP")
        .map(|p| (p.part_number.as_str(), p.step_repr_kind.as_str()))
        .collect();
    assert_eq!(
        faceted_masters,
        Vec::<(&str, &str)>::new(),
        "FACETED_BREP master 列表 = {faceted_masters:?}（期望空；T13 后任何退化都是不诚实表示）"
    );
    // T13：泄压阀原为 40 段回转网格（无 exact_brep → FACETED_BREP，3 项 P1）。改为精确圆柱/圆台
    // 堆叠后必须逐项对上：精确 B-Rep、MANIFOLD_SOLID_BREP、水密，且体积与改前回转体完全一致。
    let valve = find_part(&rep, "BOX-VLV-01");
    assert_eq!(
        valve.step_repr_kind, "MANIFOLD_SOLID_BREP",
        "BOX-VLV-01 step_repr_kind = {}（期望 MANIFOLD_SOLID_BREP：密封面不允许 FACETED 退化）",
        valve.step_repr_kind
    );
    assert!(valve.has_exact_brep, "BOX-VLV-01 has_exact_brep = false（期望 true）");
    assert!(valve.is_watertight, "BOX-VLV-01 is_watertight = false（期望 true）");
    assert!(
        (valve.volume_mm3 - 10545.4536).abs() <= 0.01,
        "BOX-VLV-01 volume = {:.4} mm³（期望精确堆叠复现原回转体解析体积 10545.4536 mm³，|Δ| ≤ 0.01）",
        valve.volume_mm3
    );

    // T13：活跃装配实例只允许一种 LOD 标签（原 `MIXED_ACTIVE_LOD` P1：活跃集混用 LOD100/LOD200）。
    // 非活跃导出件（`BAT-CELL-01-LOD100` / LOD300 变体 / 未使用的 `BOX-SEAL-01` 等 qty=0 记录）
    // 保留各自 LOD 语义，因此集合只对 `qty_in_pack > 0` 的活跃 master 取样。
    let mut active_lods: Vec<&str> = rep
        .parts
        .iter()
        .filter(|p| p.qty_in_pack > 0)
        .map(|p| p.lod.as_str())
        .collect();
    active_lods.sort_unstable();
    active_lods.dedup();
    assert_eq!(
        active_lods,
        vec!["LOD200"],
        "活跃实例 LOD 集合 = {active_lods:?}（期望只含 'LOD200'；混用 LOD = MIXED_ACTIVE_LOD）"
    );
    let inconsistent_repr: Vec<&str> = rep
        .parts
        .iter()
        .filter(|p| p.has_exact_brep != (p.step_repr_kind == "MANIFOLD_SOLID_BREP"))
        .map(|p| p.part_number.as_str())
        .collect();
    assert!(
        inconsistent_repr.is_empty(),
        "has_exact_brep 与 step_repr_kind 不一致的件号 = {inconsistent_repr:?}（期望为空）"
    );
    assert_eq!(
        rep.total_bom_lines, 46,
        "total_bom_lines = {}（期望精确 46 行 BOM）",
        rep.total_bom_lines
    );
    assert_eq!(
        rep.pmi_annotated_parts, 6,
        "pmi_annotated_parts = {}（期望精确 6 件带 AP242 PMI 标注）",
        rep.pmi_annotated_parts
    );

    // BAT-EP-01 是 GD&T 基准件：报告与 STEP 回读的 PMI 实体数都必须精确为 4。
    let ep = find_part(&rep, "BAT-EP-01");
    assert_eq!(
        ep.qty_in_pack, 16,
        "BAT-EP-01 qty_in_pack = {}（期望 16 个模组端板）",
        ep.qty_in_pack
    );
    assert_eq!(
        ep.pmi_entity_count, 4,
        "BAT-EP-01 pmi_entity_count = {}（期望精确 4 个 GD&T PMI 实体）",
        ep.pmi_entity_count
    );
    let ep_step = fs::read_to_string(out_dir.0.join(&ep.step_file))
        .unwrap_or_else(|err| panic!("read BAT-EP-01 STEP '{}' failed: {err}", ep.step_file));
    let ep_pmi = census_step_pmi(&ep_step).total;
    assert_eq!(
        ep_pmi, 4,
        "BAT-EP-01 STEP 回读 PMI 实体 = {ep_pmi}（期望精确 4，与报告 pmi_entity_count 一致）"
    );

    // 包络与模块包络必须与设计值逐轴**完全相等**（f64 相等，不设容差）。
    let expected_envelope = [869.2_f64, 322.0_f64, 254.0_f64];
    assert_eq!(
        rep.box_envelope_mm, expected_envelope,
        "box_envelope_mm = {:?}（期望精确 {:?}，逐轴 f64 相等）",
        rep.box_envelope_mm, expected_envelope
    );
    let expected_module_envelope = [162.3_f64, 131.0_f64, 198.0_f64];
    assert_eq!(
        rep.module_envelope_mm, expected_module_envelope,
        "module_envelope_mm = {:?}（期望精确 {:?}，逐轴 f64 相等）",
        rep.module_envelope_mm, expected_module_envelope
    );

    // BOM 质量只用契约 DEC-04 `mass_budget_kg` 的 71.8 ± 1.5 kg 区间，不外扩。
    // （T14 基线同步：`MANUAL_TARGET_MASS_KG` 由手册旧口径 69.9 对齐到契约既定值 71.8；
    //   容差 ±1.5 kg 与判据语义不变，区间 = [70.3, 73.3] kg。）
    let target_mass = FsecBatterySpec::MANUAL_TARGET_MASS_KG;
    let mass_tol = FsecBatterySpec::MANUAL_MASS_TOL_KG;
    assert!(
        rep.total_bom_mass_kg.is_finite() && (rep.total_bom_mass_kg - target_mass).abs() <= mass_tol,
        "total_bom_mass_kg = {:.4} kg（期望 {target_mass:.1} ± {mass_tol:.1} kg = [{:.1}, {:.1}] kg；几何质量 = {:.4} kg）",
        rep.total_bom_mass_kg,
        target_mass - mass_tol,
        target_mass + mass_tol,
        rep.total_geom_mass_kg
    );

    // ------------------------------------------------------------------
    // 2b. DEC-05 质量模型（T14）：活跃件几何质量 vs BOM 质量必须全部 ≤3%（PART_MASS_DRIFT → 0）
    //     口径：自制件 BOM 登记 = 实测几何质量（真实材料密度）；外购/简化代理件为质量等效实体。
    // ------------------------------------------------------------------
    let mass_drift_parts: Vec<String> = rep
        .parts
        .iter()
        .filter(|p| p.qty_in_pack > 0 && p.unit_mass_bom_kg > 1e-6)
        .filter_map(|p| {
            let pct = (p.unit_mass_geom_kg - p.unit_mass_bom_kg).abs() / p.unit_mass_bom_kg * 100.0;
            (pct > 3.0).then(|| {
                format!(
                    "{}(geom={:.5} bom={:.5} {:.1}%, {:?})",
                    p.part_number, p.unit_mass_geom_kg, p.unit_mass_bom_kg, pct, p.mass_model
                )
            })
        })
        .collect();
    assert!(
        mass_drift_parts.is_empty(),
        "活跃件几何质量 vs BOM 质量偏差 >3% 的件（期望 0 件，PART_MASS_DRIFT）：{mass_drift_parts:?}"
    );
    // 整包两种口径的总质量必须一致（DEC-05 的目标：几何不再给出假质量）。
    let mass_basis_gap = (rep.total_bom_mass_kg - rep.total_geom_mass_kg).abs();
    assert!(
        mass_basis_gap <= 0.5,
        "整包 total_bom_mass_kg = {:.4} kg vs total_geom_mass_kg = {:.4} kg 相差 {:.4} kg（DEC-05 要求 ≤0.5 kg；>0.5 说明仍有活性件几何质量失真）",
        rep.total_bom_mass_kg,
        rep.total_geom_mass_kg,
        mass_basis_gap
    );

    // ------------------------------------------------------------------
    // 2. 统一 STEP：体积基线、L1 层次树、NAUO 数、退化实体数
    // ------------------------------------------------------------------
    assert!(
        rep.unified_step_bytes < 40 * 1024 * 1024,
        "unified STEP 体积 = {} bytes（契约上限 40 MB）",
        rep.unified_step_bytes
    );
    // 体积守卫：只约束"装配体确实是一个紧凑的流形 STEP"，不用逐字节相等去冻结几何。
    // 逐字节相等会把任何合法几何改进（支架、沉孔、线束端接、O 型圈卡圈）判成"回归"，
    // 从而反向禁止真实的工程修复；结构正确性由下文的 L1 层次树 / NAUO 计数 / 退化实体数
    // 与五维门禁断言保证。
    assert!(
        (4_000_000..=9_000_000).contains(&rep.unified_step_bytes),
        "unified_step_bytes = {}（期望落在 4–9 MB 紧凑区间；>9 MB 说明装配膨胀，<4 MB 说明实体缺失）",
        rep.unified_step_bytes
    );
    let unified_text = fs::read_to_string(out_dir.0.join(&rep.unified_step_file))
        .unwrap_or_else(|err| panic!("read unified STEP '{}' failed: {err}", rep.unified_step_file));
    assert!(
        unified_text.contains("PRODUCT('BAT-ASM'"),
        "unified STEP 缺少根 PRODUCT('BAT-ASM')"
    );
    const L1_GROUPS: [&str; 6] = ["BAT-MOD-ASM", "BOX-ASM", "THM-ASM", "HV-ASM", "LV-ASM", "CAB-ASM"];
    for group in L1_GROUPS {
        assert!(
            unified_text.contains(&format!("PRODUCT('{group}'")),
            "unified STEP 缺少 L1 子装配 PRODUCT('{group}')（装配树退回扁平）"
        );
    }
    let nauo_count = unified_text.matches("NEXT_ASSEMBLY_USAGE_OCCURRENCE(").count();
    let expected_nauo = rep.total_pack_instances + L1_GROUPS.len();
    assert_eq!(
        nauo_count,
        expected_nauo,
        "unified STEP NAUO 数 = {nauo_count}（期望 {} 个实例 + {} 个 L1 子装配节点 = {expected_nauo}）",
        rep.total_pack_instances,
        L1_GROUPS.len()
    );
    let faceted_breps_in_step = unified_text.matches("FACETED_BREP(").count();
    assert_eq!(
        faceted_breps_in_step, rep.faceted_brep_masters,
        "unified STEP 内 FACETED_BREP 实体 = {faceted_breps_in_step}（期望 {}，与报告 faceted_brep_masters 一致）",
        rep.faceted_brep_masters
    );

    // LOD100 电芯解析回读：水密 + 体积精确（8 × 130 × 180 mm³，|Δ| < 1e-3 mm³）。
    let cell_lod100 = find_part(&rep, "BAT-CELL-01-LOD100");
    let cell_step = fs::read_to_string(out_dir.0.join(&cell_lod100.step_file))
        .unwrap_or_else(|err| panic!("read BAT-CELL-01-LOD100 STEP '{}' failed: {err}", cell_lod100.step_file));
    let parsed_cell = StepPart21Parser::parse_stp_to_solid(&cell_step)
        .unwrap_or_else(|err| panic!("parse BAT-CELL-01-LOD100 STEP failed: {err}"));
    let cell_brep = tessellate_exact_brep_to_solid(&parsed_cell);
    assert!(
        cell_brep.is_watertight,
        "BAT-CELL-01-LOD100 回读实体非水密（is_watertight = {}）",
        cell_brep.is_watertight
    );
    let expected_cell_volume = 8.0 * 130.0 * 180.0;
    assert!(
        (cell_brep.volume_mm3 - expected_cell_volume).abs() < 1e-3,
        "BAT-CELL-01-LOD100 volume = {:.6} mm³（期望精确 {expected_cell_volume:.1} mm³，|Δ| < 1e-3）",
        cell_brep.volume_mm3
    );

    // ------------------------------------------------------------------
    // 3. 三套干涉配置
    // ------------------------------------------------------------------
    assert_eq!(
        rep.cfg_design_module.expected_pad_clashes, 32,
        "CFG_Design expected_pad_clashes = {}（期望精确 32 个导热垫压缩膨胀干涉）",
        rep.cfg_design_module.expected_pad_clashes
    );
    assert_eq!(
        rep.cfg_design_module.unexpected_clashes, 0,
        "CFG_Design unexpected_clashes = {}（期望 0；意外对样本 = {:?}）",
        rep.cfg_design_module.unexpected_clashes, rep.cfg_design_module.sample_pairs
    );
    assert_eq!(
        rep.cfg_design_module.hard_clashes,
        rep.cfg_design_module.expected_pad_clashes,
        "CFG_Design hard_clashes = {} 必须全部是预期 pad 干涉 {}（意外硬干涉 = {}）",
        rep.cfg_design_module.hard_clashes,
        rep.cfg_design_module.expected_pad_clashes,
        rep.cfg_design_module.unexpected_clashes
    );
    assert_eq!(
        rep.cfg_design_module.instance_count, 91,
        "CFG_Design instance_count = {}（期望精确 91：单模组设计配置）",
        rep.cfg_design_module.instance_count
    );
    assert_eq!(
        rep.cfg_assembly_pack.hard_clashes,
        0,
        "CFG_Assembly hard_clashes = {}（期望 0；样本对 = {:?}；最大穿透 = {:.3} mm）",
        rep.cfg_assembly_pack.hard_clashes,
        rep.cfg_assembly_pack.sample_pairs,
        rep.cfg_assembly_pack.max_penetration_mm
    );
    assert_eq!(
        rep.cfg_assembly_pack.unexpected_clashes, 0,
        "CFG_Assembly unexpected_clashes = {}（期望 0）",
        rep.cfg_assembly_pack.unexpected_clashes
    );
    assert_eq!(
        rep.cfg_assembly_pack.expected_pad_clashes, 0,
        "CFG_Assembly expected_pad_clashes = {}（总装态不应有压缩膨胀 pad 干涉）",
        rep.cfg_assembly_pack.expected_pad_clashes
    );
    assert_eq!(
        rep.cfg_assembly_pack.max_penetration_mm, 0.0,
        "CFG_Assembly max_penetration_mm = {}（期望精确 0.0）",
        rep.cfg_assembly_pack.max_penetration_mm
    );
    assert_eq!(
        rep.cfg_assembly_pack.instance_count, rep.total_pack_instances,
        "CFG_Assembly instance_count = {}（期望等于全部实例 {}）",
        rep.cfg_assembly_pack.instance_count, rep.total_pack_instances
    );
    assert_eq!(
        rep.cfg_service_dmu.len(),
        3,
        "CFG_Service DMU 扫描数 = {}（期望精确 3）",
        rep.cfg_service_dmu.len()
    );
    let failed_sweeps: Vec<&str> = rep
        .cfg_service_dmu
        .iter()
        .filter(|d| !d.passed || d.clashes != 0)
        .map(|d| d.check_name.as_str())
        .collect();
    assert!(
        failed_sweeps.is_empty(),
        "CFG_Service DMU 未通过的拆卸扫描 = {failed_sweeps:?}（期望空）；明细 = {:?}",
        rep.cfg_service_dmu
    );

    // ------------------------------------------------------------------
    // 4. HV 间隙 / 开孔率 / 换热面积 / 质量口径 / 包络 / 质心
    // ------------------------------------------------------------------
    assert!(
        rep.hv_min_clearance_mm >= 12.0,
        "hv_min_clearance_mm = {:.2} mm（契约判据 ≥ 12.0 mm；最近对 = {:?}）",
        rep.hv_min_clearance_mm,
        rep.hv_clearance_pair
    );
    assert!(
        rep.opening_area_ratio_pct <= 25.0,
        "opening_area_ratio_pct = {:.2}%（判据 ≤ 25.0%）",
        rep.opening_area_ratio_pct
    );
    let fin_area = rep.fin_heat_exchange_area_m2;
    assert!(
        (0.50..=0.60).contains(&fin_area),
        "fin_heat_exchange_area_m2 = {fin_area:.6} m²（设计带 0.50–0.60 m²；基线实测 0.571457 m²）"
    );
    let fin = find_part(&rep, "THM-FIN-01");
    let fin_drift = (fin.unit_mass_geom_kg - fin.unit_mass_bom_kg).abs() / fin.unit_mass_bom_kg;
    assert!(
        fin_drift <= 0.03,
        "THM-FIN-01 几何质量 {:.4} kg vs BOM {:.4} kg = {:.2}% 偏差（判据 ≤ 3%）",
        fin.unit_mass_geom_kg,
        fin.unit_mass_bom_kg,
        fin_drift * 100.0
    );
    let fan = find_part(&rep, "THM-FAN-01");
    assert_eq!(
        fan.qty_in_pack, 2,
        "THM-FAN-01 qty_in_pack = {}（期望 2 台）",
        fan.qty_in_pack
    );
    let fan_drift = (fan.unit_mass_geom_kg - fan.unit_mass_bom_kg).abs() / fan.unit_mass_bom_kg;
    assert!(
        fan_drift <= 0.03,
        "THM-FAN-01 几何质量 {:.4} kg vs BOM {:.4} kg = {:.2}% 偏差（判据 ≤ 3%）",
        fan.unit_mass_geom_kg,
        fan.unit_mass_bom_kg,
        fan_drift * 100.0
    );
    let env = &rep.envelope_audit;
    assert_eq!(
        env.criterion_z_max_mm, 254.0,
        "envelope_audit.criterion_z_max_mm = {}（期望 BOX_Z = 254.0 mm，f64 相等）",
        env.criterion_z_max_mm
    );
    assert!(
        env.fan_z_max_mm <= env.criterion_z_max_mm,
        "THM-FAN-01 实测 Z_max = {:.3} mm（判据 ≤ {:.1} mm；整包 measured_z_max_mm = {:.1} mm，归 {})",
        env.fan_z_max_mm,
        env.criterion_z_max_mm,
        env.measured_z_max_mm,
        env.measured_z_max_instance
    );
    assert!(
        env.fan_within_envelope,
        "fan_within_envelope = {}（期望 true；THM-FAN-01 Z_max = {:.3} mm vs 判据 {:.1} mm）",
        env.fan_within_envelope, env.fan_z_max_mm, env.criterion_z_max_mm
    );
    let [com_dx, com_dy, com_dz] = rep.com_offset_from_box_center_mm;
    assert!(
        com_dx.abs() < 100.0 && com_dy.abs() < 15.0,
        "CoM 相对箱体中心偏移 = [{com_dx:.2}, {com_dy:.2}, {com_dz:.2}] mm（判据 |X| < 100 mm 且 |Y| < 15 mm）"
    );

    // ------------------------------------------------------------------
    // 5. 子装配 / 图纸 / 剖面 / DMU 清单
    // ------------------------------------------------------------------
    assert_eq!(
        rep.subassembly_steps.len(),
        7,
        "subassembly_steps = {}（期望精确 7 份 L1 子装配 STEP）",
        rep.subassembly_steps.len()
    );
    assert_eq!(
        rep.drawing_files.len(),
        10,
        "drawing_files = {}（期望精确 10 份 SVG 图纸）",
        rep.drawing_files.len()
    );
    assert_eq!(
        rep.dxf_drawing_files.len(),
        10,
        "dxf_drawing_files = {}（期望精确 10 份 DXF 图纸）",
        rep.dxf_drawing_files.len()
    );
    assert_eq!(
        rep.section_drawing_files.len(),
        3,
        "section_drawing_files = {}（期望精确 3 份剖面 SVG）",
        rep.section_drawing_files.len()
    );
    assert_eq!(
        rep.dmu_checklist.len(),
        6,
        "dmu_checklist = {}（期望精确 6 项 DMU 检查）",
        rep.dmu_checklist.len()
    );
    let failed_dmu: Vec<&str> = rep
        .dmu_checklist
        .iter()
        .filter(|c| !c.passed)
        .map(|c| c.check_id.as_str())
        .collect();
    assert!(
        failed_dmu.is_empty(),
        "6 项 DMU 检查未通过 = {failed_dmu:?}（期望空）；明细 = {:?}",
        rep.dmu_checklist
    );
    assert_eq!(
        rep.manual_draft_deltas.len(),
        4,
        "manual_draft_deltas = {}（期望精确 4 项：MOD_X / BOX_X / BOX_Y / BOX_Z）",
        rep.manual_draft_deltas.len()
    );
    let delta_errors: Vec<String> = rep
        .manual_draft_deltas
        .iter()
        .filter(|d| (d.clash_free_mm - d.manual_draft_mm - d.delta_mm).abs() > 1e-9)
        .map(|d| {
            format!(
                "{}: {:.3} - {:.3} != {:.3}",
                d.dimension, d.clash_free_mm, d.manual_draft_mm, d.delta_mm
            )
        })
        .collect();
    assert!(
        delta_errors.is_empty(),
        "manual_draft_deltas 自洽性错误（clash_free - manual != delta）= {delta_errors:?}（期望空）"
    );
    let box_z_delta = rep
        .manual_draft_deltas
        .iter()
        .find(|d| d.dimension.starts_with("BOX_Z"))
        .map(|d| d.delta_mm);
    assert_eq!(
        box_z_delta,
        Some(0.0),
        "BOX_Z manual draft delta = {box_z_delta:?} mm（期望精确 0.0：手工图 254.0 = 无干涉值 254.0）"
    );
    let missing_files: Vec<&str> = rep
        .subassembly_steps
        .iter()
        .chain(rep.drawing_files.iter())
        .chain(rep.dxf_drawing_files.iter())
        .chain(rep.section_drawing_files.iter())
        .filter(|rel| !out_dir.0.join(rel.as_str()).is_file())
        .map(|rel| rel.as_str())
        .collect();
    assert!(
        missing_files.is_empty(),
        "缺失输出文件 = {missing_files:?}（期望 7 子装配 + 10 SVG + 10 DXF + 3 剖面全部落盘）"
    );

    // ------------------------------------------------------------------
    // 6. 五维硬门禁：电气连通 + 风道/密封（已达成，按精确判据锁死）
    // ------------------------------------------------------------------
    let circuit = &rep.circuit_topology_report;
    assert!(
        circuit.passed,
        "circuit_topology_report.passed = {}（期望 true）；短路 {} / 漏接 {} / 度数错误 {} / 未焊汇流排 {}",
        circuit.passed,
        circuit.short_circuits.len(),
        circuit.missing_connections.len(),
        circuit.degree_errors.len(),
        circuit.unwelded_busbars.len()
    );
    let short_sample: Vec<String> = circuit
        .short_circuits
        .iter()
        .take(5)
        .map(|s| {
            format!(
                "{}（{}）同时覆盖 {}（{}）的正负极",
                s.busbar_instance, s.busbar_part_number, s.cell_instance, s.chain_id
            )
        })
        .collect();
    assert!(
        circuit.short_circuits.is_empty(),
        "同芯正负极短路对 = {}（期望 0）；样本 = {short_sample:?}",
        circuit.short_circuits.len()
    );
    let missing_sample: Vec<String> = circuit
        .missing_connections
        .iter()
        .take(5)
        .map(|m| {
            format!(
                "{}（#{}）→ {}（#{}）链 {}",
                m.from_cell, m.from_series_index, m.to_cell, m.to_series_index, m.chain_id
            )
        })
        .collect();
    assert!(
        circuit.missing_connections.is_empty(),
        "串联漏接 = {}（期望 0）；样本 = {missing_sample:?}",
        circuit.missing_connections.len()
    );
    let degree_sample: Vec<String> = circuit
        .degree_errors
        .iter()
        .take(8)
        .map(|c| {
            format!(
                "{}（{}）degree {} / expected {}",
                c.instance_name, c.chain_id, c.degree, c.expected_degree
            )
        })
        .collect();
    assert!(
        circuit.degree_errors.is_empty(),
        "度数错误实例 = {}（期望 0）；样本 = {degree_sample:?}",
        circuit.degree_errors.len()
    );
    assert!(
        circuit.unwelded_busbars.is_empty(),
        "未达焊接判据的汇流排 = {:?}（期望空）",
        circuit.unwelded_busbars
    );
    assert!(
        circuit.invalid_links.is_empty(),
        "无效串联焊点 = {}（期望 0）；样本 = {:?}",
        circuit.invalid_links.len(),
        circuit
            .invalid_links
            .iter()
            .take(5)
            .map(|l| l.reason.as_str())
            .collect::<Vec<_>>()
    );
    assert!(
        circuit.invalid_busbars.is_empty(),
        "无效汇流排 = {}（期望 0）；样本 = {:?}",
        circuit.invalid_busbars.len(),
        circuit
            .invalid_busbars
            .iter()
            .take(5)
            .map(|b| b.reason.as_str())
            .collect::<Vec<_>>()
    );
    assert!(
        circuit.unconnected_terminals.is_empty(),
        "未接出的串端 = {}（期望 0）；样本 = {:?}",
        circuit.unconnected_terminals.len(),
        circuit
            .unconnected_terminals
            .iter()
            .take(5)
            .map(|t| format!(
                "{}（{}）#{} {:?}",
                t.cell_instance, t.chain_id, t.series_index, t.free_polarity
            ))
            .collect::<Vec<_>>()
    );
    assert!(
        circuit.unknown_items.is_empty(),
        "circuit 未决项 = {:?}（期望空；未决不许当通过）",
        circuit.unknown_items
    );
    assert_eq!(
        circuit.chain_count, 8,
        "circuit chain_count = {}（期望精确 8 条串联链）",
        circuit.chain_count
    );
    assert_eq!(
        circuit.cell_count, 128,
        "circuit cell_count = {}（期望精确 128 芯）",
        circuit.cell_count
    );
    assert_eq!(
        circuit.busbar_count, 136,
        "circuit busbar_count = {}（期望精确 136 条汇流排：120 BAT-BUS-01 + 16 BAT-XLINK-01）",
        circuit.busbar_count
    );
    assert_eq!(
        circuit.terminal_taps.len(),
        16,
        "circuit terminal_taps = {}（期望精确 16 个串端点：8 链 × 2）",
        circuit.terminal_taps.len()
    );
    assert_eq!(
        circuit.valid_links.len(),
        120,
        "circuit valid_links = {}（期望精确 120 个有效串联焊点：128 芯 - 8 链首/尾缺口）",
        circuit.valid_links.len()
    );
    let bad_chains: Vec<String> = circuit
        .chains
        .iter()
        .filter(|c| !c.complete || c.cell_count != 16 || c.missing_link_count != 0 || c.degree_error_count != 0)
        .map(|c| {
            format!(
                "{}: 芯 {} / 漏接 {} / 度数错误 {} / complete {}",
                c.chain_id, c.cell_count, c.missing_link_count, c.degree_error_count, c.complete
            )
        })
        .collect();
    assert!(
        bad_chains.is_empty(),
        "8 条串联链必须每条精确 16 芯且 complete；不合格链 = {bad_chains:?}"
    );
    let bad_degrees: Vec<String> = circuit
        .cells
        .iter()
        .filter(|c| !c.passed || c.degree != c.expected_degree || (c.degree != 1 && c.degree != 2))
        .map(|c| {
            format!(
                "{}（{}）degree {} / expected {} / passed {}",
                c.instance_name, c.chain_id, c.degree, c.expected_degree, c.passed
            )
        })
        .collect();
    assert!(
        bad_degrees.is_empty(),
        "串联度数规则（首尾=1、中间=2、无 0）被破坏的实例 = {} 个：{:?}",
        bad_degrees.len(),
        bad_degrees.iter().take(8).collect::<Vec<_>>()
    );

    let flow = &rep.flow_seal_report;
    assert!(
        flow.passed,
        "flow_seal_report.passed = {}（期望 true）；intakes = {} / wall = {} / oring = {} / band = {} / fin_base = {}；未决项 = {:?}",
        flow.passed,
        flow.intakes_passed,
        flow.wall_openings_passed,
        flow.oring_passed,
        flow.seal_band_passed,
        flow.fin_base_contacts_passed,
        flow.unknown_items
    );
    assert_eq!(
        flow.intakes.len(),
        2,
        "flow intakes = {}（期望精确 2 个进风口）",
        flow.intakes.len()
    );
    let blocked_intakes: Vec<String> = flow
        .intakes
        .iter()
        .filter(|i| i.status != IntakeSightStatus::Direct || i.blocked_count != 0 || i.unknown_count != 0)
        .map(|i| {
            format!(
                "{}: 状态 {:?} 遮挡 {} 未命中 {} 未知 {} 首次命中 {:?}",
                i.opening_id, i.status, i.blocked_count, i.no_hit_count, i.unknown_count, i.first_hit_parts
            )
        })
        .collect();
    assert!(
        blocked_intakes.is_empty(),
        "进风口直视检查失败（期望 2 个 direct、0 遮挡、0 未决）：{blocked_intakes:?}"
    );
    let starved_intakes: Vec<String> = flow
        .intakes
        .iter()
        .filter(|i| i.channel_sight_fraction < flow.criterion.intake_min_channel_fraction)
        .map(|i| {
            format!(
                "{}: 直视比例 {:.3} < 判据 {:.3}",
                i.opening_id, i.channel_sight_fraction, flow.criterion.intake_min_channel_fraction
            )
        })
        .collect();
    assert!(
        starved_intakes.is_empty(),
        "进风口通道直视比例低于判据 = {starved_intakes:?}（期望空）"
    );
    assert!(
        flow.open_wall_holes.is_empty() && flow.wall_openings_passed,
        "未封堵壁孔 = {:?}（期望空）；wall_openings_passed = {}；孔洞明细 = {:?}",
        flow.open_wall_holes,
        flow.wall_openings_passed,
        flow.wall_openings
            .iter()
            .map(|w| format!("{}: {:?} 逃逸射线 {}", w.opening_id, w.status, w.escaping_ray_count))
            .collect::<Vec<_>>()
    );
    assert!(
        flow.wall_openings_inventory_complete,
        "wall_openings_inventory_complete = {}（期望 true：孔洞清单必须完整才能声称密封）",
        flow.wall_openings_inventory_complete
    );
    assert_eq!(
        flow.wall_openings.len(),
        8,
        "壁面孔洞清单 = {} 项（期望精确 8：2 HV φ60 + 2 信号矩形 + 4 侧壁 φ25）",
        flow.wall_openings.len()
    );
    let unsealed_openings: Vec<String> = flow
        .wall_openings
        .iter()
        .filter(|w| w.status != OpeningSealStatus::Sealed || w.escaping_ray_count != 0)
        .map(|w| {
            format!(
                "{}: 状态 {:?} 逃逸射线 {} / {}",
                w.opening_id, w.status, w.escaping_ray_count, w.ray_count
            )
        })
        .collect();
    assert!(
        unsealed_openings.is_empty(),
        "未密封的壁面孔洞 = {unsealed_openings:?}（期望全部 sealed 且 0 逃逸射线）"
    );
    assert_eq!(
        flow.oring_seats.len(),
        2,
        "O 型圈落座记录 = {}（期望精确 2 个 HV 连接器）",
        flow.oring_seats.len()
    );
    let unseated_orings: Vec<String> = flow
        .oring_seats
        .iter()
        .filter(|o| o.status != OringSeatStatus::Seated)
        .map(|o| {
            format!(
                "{}（{}）状态 {:?} 凸出端板外 = {}",
                o.connector_instance,
                o.part_number,
                o.status,
                gap_text(o.protrusion_outside_mm)
            )
        })
        .collect();
    assert!(
        flow.oring_passed && unseated_orings.is_empty(),
        "O 型圈未落座 = {unseated_orings:?}（期望全部 seated；判据容差 {} mm）；oring_passed = {}",
        flow.criterion.oring_contain_tol_mm,
        flow.oring_passed
    );
    let band = flow
        .seal_band
        .as_ref()
        .unwrap_or_else(|| panic!("flow_seal_report.seal_band missing（期望 Box_EPDM_Seal 界面已声明）"));
    assert!(
        flow.seal_band_passed && band.status == SealBandStatus::Closed && band.failing_points.is_empty(),
        "密封带未闭合：status = {:?}；failing_points = {:?}；lid 接触 {}/{} / box 接触 {}/{}；max gap lid {} / box {} / band surface {}",
        band.status,
        band.failing_points,
        band.lid_contact_points,
        band.lid_points,
        band.box_contact_points,
        band.box_points,
        gap_text(band.max_lid_gap_mm),
        gap_text(band.max_box_gap_mm),
        gap_text(band.max_band_surface_gap_mm)
    );
    let seal_tol = flow.criterion.seal_contact_max_gap_mm;
    for (side, gap) in [
        ("lid", band.max_lid_gap_mm),
        ("box", band.max_box_gap_mm),
        ("band_surface", band.max_band_surface_gap_mm),
    ] {
        let Some(gap) = gap else {
            panic!("seal band {side} 间隙未测出（期望 ≤ {seal_tol} mm）")
        };
        assert!(
            gap <= seal_tol,
            "seal band {side} max gap = {gap:.6} mm（判据 ≤ {seal_tol} mm）"
        );
    }
    assert_eq!(
        flow.fin_base_contacts.len(),
        1,
        "fin_base_contacts = {}（期望精确 1 对翅片基板/托板接触）",
        flow.fin_base_contacts.len()
    );
    let fin_contact = &flow.fin_base_contacts[0];
    assert!(
        flow.fin_base_contacts_passed && fin_contact.at_contact == Some(true),
        "翅片基板未与托板接触：{} <-> {} gap = {}（期望接触，判据 ≤ {} mm）；fin_base_contacts_passed = {}",
        fin_contact.a_instance,
        fin_contact.b_instance,
        gap_text(fin_contact.gap_mm),
        seal_tol,
        flow.fin_base_contacts_passed
    );
    if let Some(gap) = fin_contact.gap_mm {
        assert!(
            gap <= seal_tol,
            "翅片基板接触间隙 = {gap:.6} mm（判据 ≤ {seal_tol} mm；{} <-> {}）",
            fin_contact.a_instance,
            fin_contact.b_instance
        );
    }
    assert!(
        flow.unknown_items.is_empty(),
        "flow_seal 未决项 = {:?}（期望空；未决不许当通过）",
        flow.unknown_items
    );

    // 五维报告的完整性：判定必须覆盖全部实例 / 全部链（这不是通过判据，只是报告自洽）。
    let anti = &rep.anti_float_report;
    assert_eq!(
        anti.instance_count, rep.total_pack_instances,
        "anti_float_report.instance_count = {}（期望等于全部实例 {}）",
        anti.instance_count, rep.total_pack_instances
    );
    assert_eq!(
        anti.instances.len(),
        rep.total_pack_instances,
        "anti_float_report.instances 行数 = {}（期望每个实例恰好一行 = {}）",
        anti.instances.len(),
        rep.total_pack_instances
    );
    let classified = anti.contact_count + anti.marginal_count + anti.floating_count + anti.unknown_count;
    assert_eq!(
        classified,
        anti.instances.len(),
        "anti-float 判定分类之和 = {}（contact {} + marginal {} + floating {} + unknown {}）必须等于实例数 {}",
        classified,
        anti.contact_count,
        anti.marginal_count,
        anti.floating_count,
        anti.unknown_count,
        anti.instances.len()
    );
    assert_eq!(
        circuit.cells.len(),
        circuit.cell_count,
        "circuit.cells 行数 = {}（期望等于 cell_count {}）",
        circuit.cells.len(),
        circuit.cell_count
    );

    // 五维汇总必须诚实地由其四维派生。L3 达成后此值必须为 true，因此再补一条硬断言：
    // 任何一维回退都会让本测试失败（原先由 3 条 #[ignore] 测试承载，现已激活）。
    let aggregate = rep.anti_float_report.passed
        && rep.circuit_topology_report.passed
        && rep.flow_seal_report.passed
        && rep.electrical_clearance_report.passed;
    assert!(
        rep.five_d_passed,
        "five_d_passed 必须为 true（L3 四维全绿）；anti_float = {}（{} floating / {} marginal），circuit = {}，flow_seal = {}，electrical = {}（{} violations）",
        rep.anti_float_report.passed,
        rep.anti_float_report.floating_instances.len(),
        rep.anti_float_report.marginal_instances.len(),
        rep.circuit_topology_report.passed,
        rep.flow_seal_report.passed,
        rep.electrical_clearance_report.passed,
        rep.electrical_clearance_report.violations.len()
    );
    assert_eq!(
        rep.five_d_passed, aggregate,
        "five_d_passed = {}（期望等于四维派生值 {}）",
        rep.five_d_passed, aggregate
    );

    // ------------------------------------------------------------------
    // 7. 关键密封件/结构件：必须精确 MANIFOLD_SOLID_BREP，杜绝 FACETED 退化
    // ------------------------------------------------------------------
    const KEY_PARTS: [(&str, usize); 5] = [
        ("BOX-LID-01", 1),
        ("HV-CON-01", 2),
        ("BOX-BOT-01", 1),
        ("BAT-EP-01", 16),
        ("BOX-BRK-01", 4),
    ];
    for (part_number, expected_qty) in KEY_PARTS {
        let part = find_part(&rep, part_number);
        assert_eq!(
            part.qty_in_pack, expected_qty,
            "{part_number} qty_in_pack = {}（期望 {expected_qty}）",
            part.qty_in_pack
        );
        assert_eq!(
            part.step_repr_kind, "MANIFOLD_SOLID_BREP",
            "{part_number} step_repr_kind = {}（期望精确 MANIFOLD_SOLID_BREP；密封/结构关键件不允许 FACETED_BREP 退化）",
            part.step_repr_kind
        );
        assert!(part.has_exact_brep, "{part_number} has_exact_brep = false（期望 true）");
        assert!(part.is_watertight, "{part_number} is_watertight = false（期望 true）");
    }
}

// ======================================================================
// L3 五维/外廓门禁 —— 2026-12-11 全部达成，已作为**硬断言**激活（无 #[ignore]）。
// 任何一维回退都会让测试失败；禁止为了让它们通过而放宽判据。
// ======================================================================

/// L3 防悬空门禁 —— **已达成（2026-12-11）**。
///
/// 曾经：137 floating（P0-6 真悬空 + M5 螺母/φ5 拉杆正常 0.25 mm 间隙配合被误判）。
/// 现在：floating **0**、unknown 0、`passed == true`。修法：
/// ① P0-6 位置级修复（TSAL 移出箱外、NTC/从机/隔板/HVD/BSPD/MSD 贴装到基体、线束端接）；
/// ② 新增 `HV-CON-BSH-01` 对中衬套，使连接器径向/轴向受约束；
/// ③ 5D 增加"受约束间隙配合"分类（必须由调用方显式声明 `clearance_fit_pairs`，禁止按件号猜测）。
/// 阈值不变：接触 ≤ 0.05 mm、悬空 > 0.2 mm。
#[test]
fn fsec_l3_anti_float_report_has_no_floating_instance() {
    let (_out_dir, rep) = build_pack("anti_float");
    let report = &rep.anti_float_report;
    let floating_sample: Vec<String> = report
        .floating_instances
        .iter()
        .take(10)
        .map(|i| {
            format!(
                "{}（{}）gap {} verdict {:?}",
                i.instance_name,
                i.part_number,
                gap_text(i.min_gap_mm),
                i.verdict
            )
        })
        .collect();
    assert_eq!(
        report.floating_count, 0,
        "anti_float_report.floating_count = {}（目标 0）；判据：接触 ≤ {} mm、悬空 > {} mm；前 10 个悬空实例 = {floating_sample:?}",
        report.floating_count,
        report.criterion.contact_max_gap_mm,
        report.criterion.float_min_gap_mm
    );
    assert!(
        report.floating_instances.is_empty(),
        "anti_float_report.floating_instances = {} 个（目标空）；样本 = {floating_sample:?}",
        report.floating_instances.len()
    );
    let still_floating: Vec<String> = report
        .instances
        .iter()
        .filter(|i| i.verdict == SupportVerdict::Floating)
        .map(|i| format!("{}（{}）gap {}", i.instance_name, i.part_number, gap_text(i.min_gap_mm)))
        .collect();
    assert!(
        still_floating.is_empty(),
        "逐实例判定表仍有 {} 个 Floating：{:?}",
        still_floating.len(),
        still_floating.iter().take(10).collect::<Vec<_>>()
    );
    assert_eq!(
        report.unknown_count, 0,
        "anti_float_report.unknown_count = {}（目标 0：未知不许当通过）",
        report.unknown_count
    );
    assert!(
        report.passed,
        "anti_float_report.passed = {}（目标 true）",
        report.passed
    );
}

/// L3 电气间隙门禁 —— **已达成（2026-12-11）**。
///
/// 曾经：242 violations（最小 0.20 mm `Cab_HV_Harness↔Box_Side_LH`），多为把器件安装界面
/// （HV 继电器/熔断器坐在托板与 FR4 上）误判成裸带电体对地间隙。
/// 现在：violations **0**、裸导体最小间隙 **24.75 mm ≥ 12 mm**、unknown 0。
/// 修法：5D 引入三类划分（裸带电导体 / 带绝缘外壳器件 / 安装或绝缘界面），
/// 只对"裸带电导体 ↔ 非绝缘体"判 12 mm；分类必须由调用方显式声明，未分类 HV 实例直接 fail。
#[test]
fn fsec_l3_electrical_clearance_has_no_violation() {
    let (_out_dir, rep) = build_pack("electrical");
    let elec = &rep.electrical_clearance_report;
    let violation_sample: Vec<String> = elec
        .violations
        .iter()
        .take(10)
        .map(|v| {
            format!(
                "{}（{}）<-> {}（{}）= {:.3} mm",
                v.a_instance, v.a_part_number, v.b_instance, v.b_part_number, v.distance_mm
            )
        })
        .collect();
    let measured_min = elec
        .min_clearance
        .as_ref()
        .map(|p| {
            format!(
                "{}（{}）<-> {}（{}）= {:.4} mm",
                p.a_instance, p.a_part_number, p.b_instance, p.b_part_number, p.distance_mm
            )
        })
        .unwrap_or_else(|| "未测出".to_string());
    assert!(
        elec.passed,
        "electrical_clearance_report.passed = {}（目标 true）；判据 min clearance = {:.1} mm；违规 {} 对，最小间隙 = {measured_min}；前 10 违规 = {violation_sample:?}",
        elec.passed, elec.criterion.min_clearance_mm, elec.violations.len()
    );
    assert!(
        elec.violations.is_empty(),
        "HV 电气间隙违规 = {} 对（目标 0，判据 ≥ {:.1} mm）；样本 = {violation_sample:?}",
        elec.violations.len(),
        elec.criterion.min_clearance_mm
    );
    let min_ok = elec
        .min_clearance
        .as_ref()
        .is_some_and(|p| p.distance_mm >= elec.criterion.min_clearance_mm);
    assert!(
        min_ok,
        "min_clearance = {measured_min}（目标 ≥ {:.1} mm）",
        elec.criterion.min_clearance_mm
    );
    assert_eq!(
        elec.unknown_pair_count, 0,
        "electrical unknown_pair_count = {}（目标 0）",
        elec.unknown_pair_count
    );
    assert!(
        elec.unknown_hv_instances.is_empty(),
        "未识别的 HV 实例 = {:?}（目标空）",
        elec.unknown_hv_instances
    );
}

/// L3 整包外廓门禁 —— **已达成（2026-12-11）**。
///
/// 曾经：`measured_z_max_mm = 380.0 mm`（`Lv_TSAL_Cockpit` 悬空在包外），28 个实例超上界。
/// 现在：`measured_z_max_mm = 254.000 mm ≤ 254.0`、超界实例 **0**。
/// 修法：TSAL 移出包外并给安装基准；24×M6 盖螺栓改沉头（盖板加 φ12.6 沉孔）；
/// 泄压阀沉入 φ30 盖孔并在箱盖绝缘衬上开 φ34 让位孔。
#[test]
fn fsec_l3_whole_pack_z_max_within_254() {
    let (_out_dir, rep) = build_pack("z_max");
    let env = &rep.envelope_audit;
    assert!(
        env.measured_z_max_mm <= env.criterion_z_max_mm,
        "整包 measured_z_max_mm = {:.3} mm（目标 ≤ {:.1} mm），超出 {:.3} mm；最高实例 = {}；超上界实例 {} 个：{:?}",
        env.measured_z_max_mm,
        env.criterion_z_max_mm,
        env.measured_z_max_mm - env.criterion_z_max_mm,
        env.measured_z_max_instance,
        env.instances_above_criterion,
        env.above_criterion_instances
    );
    assert_eq!(
        env.instances_above_criterion,
        0,
        "超包络实例 = {}（目标 0）；最高实例 = {} @ {:.3} mm；清单 = {:?}",
        env.instances_above_criterion,
        env.measured_z_max_instance,
        env.measured_z_max_mm,
        env.above_criterion_instances
    );
    assert!(
        env.above_criterion_instances.is_empty(),
        "超包络实例清单 = {:?}（目标空）",
        env.above_criterion_instances
    );
    assert!(
        env.fan_within_envelope && env.fan_z_max_mm <= env.criterion_z_max_mm,
        "THM-FAN-01 必须仍在包络内：fan_z_max_mm = {:.3} mm、fan_within_envelope = {}（判据 ≤ {:.1} mm）",
        env.fan_z_max_mm,
        env.fan_within_envelope,
        env.criterion_z_max_mm
    );
}

/// L4 交付就绪：CATIA 的 *隐藏*/*剖切* 只能交互操作（MCP 未暴露、`move_component` 也不接受箱盖这种
/// 二级子件），所以审图所需的两个视图以**派生 STEP** 形式随包交付。本断言把这件事变成机器可判：
/// 7 个载荷必须齐全、无盖文件里真的没有箱盖、三个剖切面与 2D 剖面 SVG 用的是同一个平面。
#[test]
fn fsec_l4_derived_review_payloads_are_shipped() {
    use aether_app::fsec_battery::FsecL4Kind;

    let (out_dir, rep) = build_pack("l4");

    assert_eq!(
        rep.l4_variants.len(),
        7,
        "L4 派生产物应为 7 个（1 无盖 + 3 剖切 + 3 放大试样），实测 {}：{:?}",
        rep.l4_variants.len(),
        rep.l4_variants.iter().map(|v| &v.file_rel).collect::<Vec<_>>()
    );
    let of_kind = |kind: FsecL4Kind| -> Vec<&aether_app::fsec_battery::FsecL4Variant> {
        rep.l4_variants.iter().filter(|v| v.kind == kind).collect()
    };
    assert_eq!(of_kind(FsecL4Kind::NoLid).len(), 1, "无盖总装必须恰好 1 个");
    assert_eq!(of_kind(FsecL4Kind::Section).len(), 3, "半空间剖切必须恰好 3 个");
    assert_eq!(of_kind(FsecL4Kind::Specimen).len(), 3, "放大试样必须恰好 3 个");

    // 每个载荷都必须真的落盘、非空、并且是一个能声明 schema 的 STEP。
    for variant in &rep.l4_variants {
        let path = out_dir.0.join(&variant.file_rel);
        let bytes = fs::read(&path).unwrap_or_else(|e| panic!("L4 载荷 {:?} 读不到：{e}", path));
        assert!(!bytes.is_empty(), "L4 载荷 {:?} 是空文件", path);
        assert_eq!(bytes.len(), variant.bytes, "L4 载荷 {:?} 记录字节数与实际不符", path);
        let text = String::from_utf8_lossy(&bytes);
        assert!(
            text.starts_with("ISO-10303-21;"),
            "L4 载荷 {:?} 不是 Part 21 文件，开头 = {:?}",
            path,
            text.chars().take(24).collect::<String>()
        );
        assert!(
            text.contains("FILE_SCHEMA(("),
            "L4 载荷 {:?} 没有 FILE_SCHEMA 声明",
            path
        );
        assert!(
            !text.contains("FACETED_BREP"),
            "L4 载荷 {:?} 退化成了面片体（剖切必须是精确布尔）",
            path
        );
    }

    // 无盖：箱盖与绝缘衬真的不在文件里，其余 L1 子装配仍在。
    let no_lid = of_kind(FsecL4Kind::NoLid)[0];
    let no_lid_text = fs::read_to_string(out_dir.0.join(&no_lid.file_rel)).expect("无盖 STEP 可读");
    for lid_part in ["BOX-LID-01", "BOX-LID-LINER-01"] {
        assert!(
            !no_lid_text.contains(&format!("PRODUCT('{lid_part}'")),
            "无盖总装里仍有 {lid_part}：隐藏箱盖的视图不成立"
        );
    }
    for l1 in ["BAT-MOD-ASM", "BOX-ASM", "THM-ASM", "HV-ASM", "LV-ASM", "CAB-ASM"] {
        assert!(
            no_lid_text.contains(&format!("PRODUCT('{l1}'")),
            "无盖总装丢了 L1 子装配 {l1}（层级必须与统一 STEP 一致）"
        );
    }

    // 剖切面必须与 2D 剖面 SVG 用同一组平面：X = bx/2、Y = -3.5、X = (bx-60)/2。
    let mut planes: Vec<(String, char, f64)> = rep
        .l4_variants
        .iter()
        .filter(|v| v.kind == FsecL4Kind::Section)
        .filter_map(|v| {
            let plane = v.plane?;
            Some((v.part_number.clone()?, plane.axis, plane.position_mm))
        })
        .collect();
    planes.sort_by(|a, b| a.0.cmp(&b.0));
    let bx = rep.box_envelope_mm[0];
    let expected = vec![
        ("BAT-EP-01".to_string(), 'Y', -3.5_f64),
        ("BOX-LID-01".to_string(), 'X', 0.5 * bx),
        ("THM-FIN-01".to_string(), 'X', 0.5 * (bx - 60.0)),
    ];
    assert_eq!(
        planes, expected,
        "三个剖切面必须与 2D 剖面 SVG 的平面逐一对齐（件号 / 轴 / 位置 mm）"
    );
}
