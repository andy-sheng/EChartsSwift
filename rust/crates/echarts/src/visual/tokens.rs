// Ported from echarts/src/visual/tokens.ts — keep in sync with upstream

pub mod color {
    pub const theme: [&str; 9] = [
        "#5070dd",
        "#b6d634",
        "#505372",
        "#ff994d",
        "#0ca8df",
        "#ffd10a",
        "#fb628b",
        "#785db0",
        "#3fbe95",
    ];
    pub const neutral00: &str = "#fff";
    pub const neutral05: &str = "#f4f7fd";
    pub const neutral10: &str = "#e8ebf0";
    pub const neutral15: &str = "#dbdee4";
    pub const neutral20: &str = "#cfd2d7";
    pub const neutral25: &str = "#c3c5cb";
    pub const neutral30: &str = "#b7b9be";
    pub const neutral35: &str = "#aaacb2";
    pub const neutral40: &str = "#9ea0a5";
    pub const neutral45: &str = "#929399";
    pub const neutral50: &str = "#86878c";
    pub const neutral55: &str = "#797b7f";
    pub const neutral60: &str = "#6d6e73";
    pub const neutral65: &str = "#616266";
    pub const neutral70: &str = "#54555a";
    pub const neutral75: &str = "#48494d";
    pub const neutral80: &str = "#3c3c41";
    pub const neutral85: &str = "#303034";
    pub const neutral90: &str = "#232328";
    pub const neutral95: &str = "#17171b";
    pub const neutral99: &str = "#000";
    pub const accent05: &str = "#eff1f9";
    pub const accent10: &str = "#e0e4f2";
    pub const accent15: &str = "#d0d6ec";
    pub const accent20: &str = "#c0c9e6";
    pub const accent25: &str = "#b1bbdf";
    pub const accent30: &str = "#a1aed9";
    pub const accent35: &str = "#91a0d3";
    pub const accent40: &str = "#8292cc";
    pub const accent45: &str = "#7285c6";
    pub const accent50: &str = "#6578ba";
    pub const accent55: &str = "#5c6da9";
    pub const accent60: &str = "#536298";
    pub const accent65: &str = "#4a5787";
    pub const accent70: &str = "#404c76";
    pub const accent75: &str = "#374165";
    pub const accent80: &str = "#2e3654";
    pub const accent85: &str = "#252b43";
    pub const accent90: &str = "#1b2032";
    pub const accent95: &str = "#121521";
    pub const transparent: &str = "rgba(0,0,0,0)";
    pub const highlight: &str = "rgba(255,231,130,0.8)";
    pub const primary: &str = "#3c3c41";
    pub const secondary: &str = "#54555a";
    pub const tertiary: &str = "#6d6e73";
    pub const quaternary: &str = "#86878c";
    pub const disabled: &str = "#cfd2d7";
    pub const border: &str = "#b7b9be";
    pub const borderTint: &str = "#cfd2d7";
    pub const borderShade: &str = "#9ea0a5";
    pub const background: &str = "#f4f7fd";
    pub const backgroundTint: &str = "rgba(234,237,245,0.5)";
    pub const backgroundTransparent: &str = "rgba(255,255,255,0)";
    pub const backgroundShade: &str = "#e8ebf0";
    pub const shadow: &str = "rgba(0,0,0,0.2)";
    pub const shadowTint: &str = "rgba(129,130,136,0.2)";
    pub const axisLine: &str = "#54555a";
    pub const axisLineTint: &str = "#9ea0a5";
    pub const axisTick: &str = "#54555a";
    pub const axisTickMinor: &str = "#6d6e73";
    pub const axisLabel: &str = "#54555a";
    pub const axisSplitLine: &str = "#dbdee4";
    pub const axisMinorSplitLine: &str = "#f4f7fd";
}

pub mod darkColor {
    pub const theme: [&str; 9] = [
        "#5070dd",
        "#b6d634",
        "#505372",
        "#ff994d",
        "#0ca8df",
        "#ffd10a",
        "#fb628b",
        "#785db0",
        "#3fbe95",
    ];
    pub const neutral00: &str = "rgba(0,0,0,1)";
    pub const neutral05: &str = "rgba(4,8,16,1)";
    pub const neutral10: &str = "rgba(23,27,33,1)";
    pub const neutral15: &str = "rgba(40,44,52,1)";
    pub const neutral20: &str = "rgba(58,62,68,1)";
    pub const neutral25: &str = "rgba(74,77,84,1)";
    pub const neutral30: &str = "rgba(91,94,100,1)";
    pub const neutral35: &str = "rgba(106,109,116,1)";
    pub const neutral40: &str = "rgba(122,125,131,1)";
    pub const neutral45: &str = "rgba(137,138,144,1)";
    pub const neutral50: &str = "rgba(152,153,157,1)";
    pub const neutral55: &str = "rgba(167,168,170,1)";
    pub const neutral60: &str = "rgba(179,180,183,1)";
    pub const neutral65: &str = "rgba(191,192,194,1)";
    pub const neutral70: &str = "rgba(203,203,206,1)";
    pub const neutral75: &str = "rgba(214,214,216,1)";
    pub const neutral80: &str = "rgba(223,223,225,1)";
    pub const neutral85: &str = "rgba(232,232,234,1)";
    pub const neutral90: &str = "rgba(240,240,241,1)";
    pub const neutral95: &str = "rgba(247,247,248,1)";
    pub const neutral99: &str = "rgba(255,255,255,1)";
    pub const accent05: &str = "rgba(68,76,107,1)";
    pub const accent10: &str = "rgba(78,87,119,1)";
    pub const accent15: &str = "rgba(86,96,133,1)";
    pub const accent20: &str = "rgba(94,107,147,1)";
    pub const accent25: &str = "rgba(106,117,157,1)";
    pub const accent30: &str = "rgba(119,130,166,1)";
    pub const accent35: &str = "rgba(132,142,175,1)";
    pub const accent40: &str = "rgba(145,154,184,1)";
    pub const accent45: &str = "rgba(159,166,192,1)";
    pub const accent50: &str = "rgba(175,181,201,1)";
    pub const accent55: &str = "rgba(193,196,209,1)";
    pub const accent60: &str = "rgba(208,211,220,1)";
    pub const accent65: &str = "rgba(223,225,231,1)";
    pub const accent70: &str = "rgba(238,239,243,1)";
    pub const accent75: &str = "rgba(253,253,254,1)";
    pub const accent80: &str = "rgba(255,255,255,1)";
    pub const accent85: &str = "rgba(255,255,255,1)";
    pub const accent90: &str = "rgba(255,255,255,1)";
    pub const accent95: &str = "rgba(255,255,255,1)";
    pub const transparent: &str = "rgba(255,255,255,0)";
    pub const highlight: &str = "rgba(255,231,130,0.4)";
    pub const primary: &str = "rgba(223,223,225,1)";
    pub const secondary: &str = "rgba(203,203,206,1)";
    pub const tertiary: &str = "rgba(179,180,183,1)";
    pub const quaternary: &str = "rgba(152,153,157,1)";
    pub const disabled: &str = "rgba(58,62,68,1)";
    pub const border: &str = "rgba(91,94,100,1)";
    pub const borderTint: &str = "rgba(58,62,68,1)";
    pub const borderShade: &str = "rgba(122,125,131,1)";
    pub const background: &str = "rgba(4,8,16,1)";
    pub const backgroundTint: &str = "rgba(16,20,30,0.5)";
    pub const backgroundTransparent: &str = "rgba(0,0,0,0)";
    pub const backgroundShade: &str = "rgba(23,27,33,1)";
    pub const shadow: &str = "rgba(255,255,255,0.2)";
    pub const shadowTint: &str = "rgba(157,158,162,0.2)";
    pub const axisLine: &str = "rgba(203,203,206,1)";
    pub const axisLineTint: &str = "rgba(122,125,131,1)";
    pub const axisTick: &str = "rgba(203,203,206,1)";
    pub const axisTickMinor: &str = "rgba(179,180,183,1)";
    pub const axisLabel: &str = "rgba(203,203,206,1)";
    pub const axisSplitLine: &str = "rgba(40,44,52,1)";
    pub const axisMinorSplitLine: &str = "rgba(4,8,16,1)";
}

pub mod size {
    pub const xxs: f64 = 2.0;
    pub const xs: f64 = 5.0;
    pub const s: f64 = 10.0;
    pub const m: f64 = 15.0;
    pub const l: f64 = 20.0;
    pub const xl: f64 = 30.0;
    pub const xxl: f64 = 40.0;
    pub const xxxl: f64 = 50.0;
}
