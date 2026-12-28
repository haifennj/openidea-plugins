//! The fixed export groups, ported verbatim from the IntelliJ plugin's
//! `FileExportPathList`. Paths are relative to the AWS release directory.

#[allow(dead_code)]
pub struct ExportSpec {
    /// The original `plugin.xml` action id suffix (`Action20` -> `"20"`).
    pub action_id: &'static str,
    /// 1 = shown in the original Tools menu, 2 = behind "一键导出(更多)".
    pub level: u8,
    /// The AWS runtime generation these paths target (6 or 7).
    pub ver: u8,
    /// The display name without the " (AWS7)" suffix.
    pub name: &'static str,
    /// Paths relative to the release directory; missing ones are skipped.
    pub paths: &'static [&'static str],
}

pub const EXPORTS: &[ExportSpec] = &[
    ExportSpec {
        action_id: "20",
        level: 1,
        ver: 6,
        name: "一键导出(流程运行PC)",
        paths: &[
            "apps/install/_bpm.portal/template/page/client.bpm.process.running.import.js.htm",
            "apps/install/_platform.runtime/template/page/client.bpm.process.running.import.js.htm",
            "webserver/webapps/portal/apps/_bpm.portal/process/running",
            "webserver/webapps/portal/apps/_platform.runtime/process/running",
        ],
    },
    ExportSpec {
        action_id: "30",
        level: 1,
        ver: 7,
        name: "一键导出(流程运行PC-低版浏览器)",
        paths: &[
            "apps/install/_platform.runtime/template/page/client.bpm.process.running.import.js.70.htm",
            "webserver/webapps/portal/apps/_platform.runtime/process/running-70",
        ],
    },
    ExportSpec {
        action_id: "40",
        level: 1,
        ver: 6,
        name: "一键导出(流程运行Mobile)",
        paths: &[
            "apps/install/_bpm.portal/template/page/client.bpm.process.running.mobile.import.js.htm",
            "apps/install/_platform.runtime/template/page/client.bpm.process.running.mobile.import.js.htm",
            "webserver/webapps/portal/apps/_bpm.portal/process/running-mobile",
            "webserver/webapps/portal/apps/_platform.runtime/process/running-mobile",
        ],
    },
    ExportSpec {
        action_id: "50",
        level: 1,
        ver: 6,
        name: "一键导出(表单设计器)",
        paths: &[
            "apps/install/_bpm.platform/template/page/console.m.form.designer.plus.htm",
            "apps/install/_platform.infra/template/page/console.m.form.designer.plus.htm",
            "webserver/webapps/portal/apps/_bpm.platform/form/designer/main",
            "webserver/webapps/portal/apps/_platform.infra/model/form/designer/main",
        ],
    },
    ExportSpec {
        action_id: "60",
        level: 1,
        ver: 6,
        name: "一键导出(流程设计器)",
        paths: &[
            "apps/install/_bpm.platform/template/page/console.m.process.designer.htm",
            "apps/install/_platform.infra/template/page/console.m.process.designer.htm",
            "webserver/webapps/portal/apps/_bpm.platform/process/designer",
            "webserver/webapps/portal/apps/_platform.infra/model/process/designer/main",
        ],
    },
    ExportSpec {
        action_id: "80",
        level: 2,
        ver: 6,
        name: "一键导出(实例运行管理)",
        paths: &[
            "apps/install/_bpm.platform/template/page/console.prm.home.vue.htm",
            "apps/install/_platform.infra/template/page/console.prm.home.vue.htm",
            "webserver/webapps/portal/apps/_bpm.platform/process/prm",
            "webserver/webapps/portal/apps/_platform.infra/model/process/prm",
        ],
    },
    ExportSpec {
        action_id: "100",
        level: 1,
        ver: 6,
        name: "一键导出(视图PC)",
        paths: &[
            "apps/install/_bpm.portal/template/page/client.data.window.portal.htm",
            "apps/install/_platform.runtime/template/page/client.data.window.portal.htm",
            "webserver/webapps/portal/apps/_bpm.portal/dw/exec/main",
            "webserver/webapps/portal/apps/_platform.runtime/dw/exec/main",
        ],
    },
    ExportSpec {
        action_id: "110",
        level: 1,
        ver: 7,
        name: "一键导出(视图PC-低版浏览器)",
        paths: &[
            "apps/install/_platform.runtime/template/page/client.data.window.portal.70.htm",
            "webserver/webapps/portal/apps/_platform.runtime/dw/exec/main-70",
        ],
    },
    ExportSpec {
        action_id: "120",
        level: 1,
        ver: 6,
        name: "一键导出(视图Mobile)",
        paths: &[
            "apps/install/_bpm.portal/template/page/client.data.window.portal.mobile.htm",
            "apps/install/_platform.runtime/template/page/client.data.window.portal.mobile.htm",
            "webserver/webapps/portal/apps/_bpm.portal/dw/exec/mobile",
            "webserver/webapps/portal/apps/_platform.runtime/dw/exec/mobile",
        ],
    },
    ExportSpec {
        action_id: "130",
        level: 1,
        ver: 6,
        name: "一键导出(视图设计器)",
        paths: &[
            "apps/install/_bpm.platform/template/page/console.m.dw.design.plus.htm",
            "apps/install/_platform.infra/template/page/console.m.dw.design.plus.htm",
            "webserver/webapps/portal/apps/_bpm.platform/dw/designer-plus/main",
            "webserver/webapps/portal/apps/_platform.infra/model/dw/designer-plus/main",
        ],
    },
    ExportSpec {
        action_id: "150",
        level: 1,
        ver: 6,
        name: "一键导出(图表运行PC)",
        paths: &[
            "apps/install/_bpm.portal/template/page/client.dashboard.portal.htm",
            "apps/install/_platform.runtime/template/page/client.dashboard.portal.htm",
            "webserver/webapps/portal/apps/_bpm.portal/dashboard/exec/main",
            "webserver/webapps/portal/apps/_platform.runtime/dashboard/exec/main",
        ],
    },
    ExportSpec {
        action_id: "160",
        level: 1,
        ver: 7,
        name: "一键导出(图表运行PC-低版浏览器)",
        paths: &[
            "apps/install/_platform.runtime/template/page/client.dashboard.portal.70.htm",
            "webserver/webapps/portal/apps/_platform.runtime/dashboard/exec/main-70",
        ],
    },
    ExportSpec {
        action_id: "170",
        level: 1,
        ver: 6,
        name: "一键导出(图表运行Mobile)",
        paths: &[
            "apps/install/_bpm.portal/template/page/client.dashboard.mobile.home.htm",
            "webserver/webapps/portal/apps/_bpm.portal/dashboard/mobile/main",
            "apps/install/_platform.runtime/template/page/client.dashboard.mobile.home.htm",
            "webserver/webapps/portal/apps/_platform.runtime/dashboard/mobile/main",
        ],
    },
    ExportSpec {
        action_id: "180",
        level: 1,
        ver: 6,
        name: "一键导出(图表设计器)",
        paths: &[
            "apps/install/_bpm.platform/template/page/console.m.dashboard.designer.plus.htm",
            "webserver/webapps/portal/apps/_bpm.platform/dashboard-plus/main",
            "apps/install/_platform.infra/template/page/console.m.dashboard.designer.plus.htm",
            "webserver/webapps/portal/apps/_platform.infra/model/dashboard-plus/main",
        ],
    },
    ExportSpec {
        action_id: "500",
        level: 2,
        ver: 7,
        name: "一键导出(数据大屏-运行)",
        paths: &[
            "apps/install/_platform.infra/template/page/console.m.datav.designer.htm",
            "webserver/webapps/portal/apps/_platform.infra/model/datav/designer/main",
        ],
    },
    ExportSpec {
        action_id: "510",
        level: 2,
        ver: 7,
        name: "一键导出(数据大屏-设计器)",
        paths: &[
            "apps/install/_platform.runtime/template/page/client.m.datav.running.htm",
            "webserver/webapps/portal/apps/_platform.runtime/datav",
        ],
    },
    ExportSpec {
        action_id: "530",
        level: 2,
        ver: 7,
        name: "一键导出(门户管理)",
        paths: &[
            "apps/install/_platform.infra/template/page/console.p.portal.management.htm",
            "webserver/webapps/portal/apps/_platform.infra/portal/portal-management/main",
        ],
    },
    ExportSpec {
        action_id: "540",
        level: 2,
        ver: 7,
        name: "一键导出(门户运行)",
        paths: &[
            "apps/install/_platform.runtime/template/page/client.p.portal.runtime.js.htm",
            "webserver/webapps/portal/apps/_platform.runtime/portal-running/main",
        ],
    },
    ExportSpec {
        action_id: "550",
        level: 2,
        ver: 7,
        name: "一键导出(门户运行-低版浏览器)",
        paths: &[
            "apps/install/_platform.runtime/template/page/client.p.portal.runtime.js.70.htm",
            "webserver/webapps/portal/apps/_platform.runtime/portal-running/main-70",
        ],
    },
    ExportSpec {
        action_id: "560",
        level: 2,
        ver: 7,
        name: "一键导出(门户运行-移动端)",
        paths: &[
            "apps/install/_platform.runtime/template/page/client.p.portal.runtime.js.mobile.htm",
            "webserver/webapps/portal/apps/_platform.runtime/portal-running/mobile",
        ],
    },
    ExportSpec {
        action_id: "579",
        level: 2,
        ver: 6,
        name: "一键导出(存储模型-设计器)",
        paths: &[
            "apps/install/_bpm.platform/template/page/console.m.bo.modeler.htm",
            "webserver/webapps/portal/apps/_bpm.platform/bo/modeler/main",
            "apps/install/_platform.infra/template/page/console.m.bo.modeler.htm",
            "webserver/webapps/portal/apps/_platform.infra/model/bo/modeler/main",
        ],
    },
    ExportSpec {
        action_id: "580",
        level: 2,
        ver: 6,
        name: "一键导出(字典模型-设计器)",
        paths: &[
            "apps/install/_bpm.platform/template/page/console.m.xml.dictionary.designer.htm",
            "webserver/webapps/portal/apps/_bpm.platform/dictionary",
            "apps/install/_platform.infra/template/page/console.m.xml.dictionary.designer.htm",
            "webserver/webapps/portal/apps/_platform.infra/model/dictionary",
        ],
    },
    ExportSpec {
        action_id: "590",
        level: 2,
        ver: 7,
        name: "一键导出(自动化-设计器)",
        paths: &[
            "apps/install/_platform.infra/template/page/console.m.automation.designer.htm",
            "webserver/webapps/portal/apps/_platform.infra/model/automation/designer/main",
        ],
    },
    ExportSpec {
        action_id: "600",
        level: 2,
        ver: 6,
        name: "一键导出(业务建模)",
        paths: &[
            "apps/install/_bpm.platform/template/page/console.m.model.repository.htm",
            "apps/install/_platform.infra/template/page/console.m.model.repository.htm",
            "webserver/webapps/portal/apps/_bpm.platform/model-repository",
            "webserver/webapps/portal/apps/_platform.infra/model/model-repository",
        ],
    },
    ExportSpec {
        action_id: "601",
        level: 2,
        ver: 6,
        name: "一键导出(工作箱)",
        paths: &[
            "apps/install/_bpm.portal/template/page/client.bpm.worklist.task.second.ver.htm",
            "webserver/webapps/portal/apps/_bpm.portal/worklist",
            "apps/install/_platform.runtime/template/page/client.bpm.worklist.htm",
            "webserver/webapps/portal/apps/_platform.runtime/worklist",
        ],
    },
    ExportSpec {
        action_id: "620",
        level: 2,
        ver: 7,
        name: "一键导出(awsui@3.3.0)",
        paths: &["webserver/webapps/portal/commons/js/vue/awsui@3.3.0"],
    },
    ExportSpec {
        action_id: "621",
        level: 2,
        ver: 7,
        name: "一键导出(awsui@3.3.0-70)",
        paths: &["webserver/webapps/portal/commons/js/vue/awsui@3.3.0-70"],
    },
    ExportSpec {
        action_id: "630",
        level: 2,
        ver: 7,
        name: "一键导出(awsui@3.4.0)",
        paths: &["webserver/webapps/portal/commons/js/vue/awsui@3.4.0"],
    },
    ExportSpec {
        action_id: "640",
        level: 2,
        ver: 7,
        name: "一键导出(awsui@3.5.0)",
        paths: &["webserver/webapps/portal/commons/js/vue/awsui@3.5.0"],
    },
    ExportSpec {
        action_id: "641",
        level: 2,
        ver: 7,
        name: "一键导出(awsui@3.5.0-70)",
        paths: &["webserver/webapps/portal/commons/js/vue/awsui@3.5.0-70"],
    },
];

impl ExportSpec {
    /// The full title shown in the IDE: the original name plus the AWS7 marker
    /// the IntelliJ plugin appended for version 7 entries.
    pub fn title(&self) -> String {
        if self.ver == 7 {
            format!("{} (AWS7)", self.name)
        } else {
            self.name.to_string()
        }
    }

    /// The command id of this entry inside the plugin manifest.
    pub fn command_id(&self) -> String {
        format!("export-{}", self.action_id)
    }
}