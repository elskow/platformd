export type MemberForm = Record<string, string> & {
  name: string;
  kind: string;
  health: string;
  profile: string;
  image: string;
  port: string;
  mem: string;
};

export type MemberPatch = Record<string, string> & Partial<MemberForm>;

export function blankForm(blank: Record<string, string>, index: number): MemberForm {
  return {
    ...blank,
    name: "",
    port: String(8100 + index),
  } as MemberForm;
}
