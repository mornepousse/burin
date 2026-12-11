//! The fields a line of a post processor file names in square brackets: finding them, and the ones Burin knows.

/// The fields a line names, without the `!` of those written even when they haven't changed.
pub(super) fn tokens_in(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(start) = rest.find('[') {
        let after = &rest[start + 1..];
        let Some(end) = after.find(']') else { break };
        out.push(after[..end].trim().trim_end_matches('!').to_uppercase());
        rest = &after[end + 1..];
    }
    out
}

pub(super) fn is_known_field(token: &str) -> bool {
    matches!(
        token,
        "I" | "J"
            | "IA"
            | "JA"
            | "R"
            | "X"
            | "Y"
            | "Z"
            | "XH"
            | "YH"
            | "ZH"
            | "F"
            | "FC"
            | "FP"
            | "S"
            | "N"
            | "T"
            | "LIST_T"
            | "SAFEZ"
            | "DWELL"
            | "XMIN"
            | "XMAX"
            | "YMIN"
            | "YMAX"
            | "ZMIN"
            | "ZMAX"
            | "XLENGTH"
            | "YLENGTH"
            | "ZLENGTH"
            | "TP_FILENAME"
            | "TP_DIR"
            | "TP_EXT"
            | "PATHNAME"
            | "TOOLPATH_NAME"
            | "TOOLPATHS_OUTPUT"
            | "TOOLNAME"
            | "TOOL_NAME"
            | "LIST_TOOLNAME"
            | "TOOL_DIAMETER"
            | "DATE"
            | "TIME"
            | "PRODUCT"
            | "FILE_NOTES"
            | "TOOLPATH_NOTES"
            | "TOOL_NOTES"
            | "UNITS"
            | "UNIT_CODE"
            | "G64"
    )
}
