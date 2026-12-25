export const toward = (color, goal, share) =>
  color.map((channel, i) => channel + (goal[i] - channel) * share);
