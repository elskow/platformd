export type AuthFocus = "idle" | "username" | "password" | "confirm";

export interface AuthMood {
  focus: AuthFocus;
  usernameLength: number;
  passwordVisible: boolean;
  pending: boolean;
  hasError: boolean;
  errorKey: number;
}

export type BuddyExpression = "idle" | "curious" | "hiding" | "peeking" | "happy" | "oops";

export type PodId = "pod1" | "pod2" | "pod3";

export interface SparkBurst {
  id: number;
  x: number;
  y: number;
}
