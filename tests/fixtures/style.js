export default {
  display: () => [
    ui.field(gp.div().style({
      display: "Flex",
      flex_wrap: "Wrap",
      align_items: "Center",
      gap: { width: "8px", height: "4px" },
      size: { width: "100%", height: "64px" },
      text: { color: "#edf3fa", font_size: "13px" },
      bg: "#171b22",
    })),
  ],
};
