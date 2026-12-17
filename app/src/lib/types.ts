// TypeScript mirror of keytier-core's JSON model (camelCase).

export type RoomKind =
  | 'classroom' | 'office' | 'admin' | 'clinic' | 'mechanical' | 'electrical' | 'storage'
  | 'restroom' | 'corridor' | 'assembly' | 'kitchen' | 'library' | 'lab' | 'other';
export type Orientation = 'horizontal' | 'vertical';
export type Hardware = 'cylindrical' | 'mortise' | 'rim' | 'sfic' | 'padlock' | 'other';
export type CopyStatus = 'in-stock' | 'issued' | 'lost' | 'stolen' | 'destroyed';
export type Severity = 'error' | 'warning' | 'info';

export interface Meta { name: string; organization: string; createdAt: string; modifiedAt: string; notes: string }
export interface Floor { id: string; name: string; building: string; level: number; width: number; height: number }
export interface Room { id: string; floorId: string; name: string; number: string; kind: RoomKind; x: number; y: number; w: number; h: number }
export interface Door {
  id: string; floorId: string; roomId?: string | null; number: string; name: string; x: number; y: number;
  orientation: Orientation; exterior: boolean; keyedAlike?: string | null; hardware: Hardware; critical: boolean;
}
export interface Role { id: string; name: string; color: string; emergency: boolean; rooms: string[]; doors: string[]; notes: string }
export interface Person { id: string; name: string; title: string; roleIds: string[]; email: string; phone: string; active: boolean }

export interface Profile {
  id: string; name: string; manufacturer: string; pins: number; minPins: number; maxPins: number;
  minDepth: number; maxDepth: number; increment: number; firstRootDepth?: number | null; macs: number;
  step: number; minMasterPin: number; maxShearPoints: number; notes: string;
}
export interface GenParams { profileId: string; pins: number; headroom: number; seed: number; maxLevels: number }
export interface Level { name: string; positions: number[]; capacity: number; used: number }
export interface KeyNode { id: string; symbol: string; name: string; parent?: string | null; level: number; bitting: string; reserved: boolean }
export interface Cylinder { doorId: string; nodeId: string; extra?: string[]; rekeyedAt?: string | null }
export interface RoleKeys { roleId: string; nodeIds: string[] }
export interface KeySystem {
  profile: Profile; params: GenParams; levels: Level[]; nodes: KeyNode[]; cylinders: Cylinder[];
  roleKeys: RoleKeys[]; revision: number; generatedAt: string;
}
export interface KeyCopy {
  id: string; nodeId: string; symbol: string; number: number; bitting: string; status: CopyStatus;
  holderId?: string | null; createdAt: string; note: string;
}
export interface Issuance {
  id: string; copyId: string; personId: string; issuedAt: string; dueAt?: string | null;
  returnedAt?: string | null; receiptNo?: string | null; receiptSig?: string | null;
}
export interface AuditEntry { seq: number; at: string; action: string; subject: string; detail: string; prev: string; hash: string }
export interface Settings { cylinderCost: number; keyCost: number; currency: string; autolockMinutes: number }
export interface SigningKeys { publicKey: string; secretKey: string }

export interface Project {
  format: number; meta: Meta; floors: Floor[]; rooms: Room[]; doors: Door[]; roles: Role[]; people: Person[];
  system?: KeySystem | null; copies: KeyCopy[]; issuances: Issuance[]; audit: AuditEntry[]; settings: Settings;
  signing?: SigningKeys | null;
}

export interface Issue {
  severity: Severity; code: string; title: string; detail: string;
  nodes?: string[]; doors?: string[]; copies?: string[];
}
export interface Stats {
  keys: number; cylinders: number; doors: number; levels: number; pairsChecked: number; unintended: number;
  maxTheoreticalKeys: number; copiesOut: number; copiesMissing: number; doorsExposed: number;
}
export interface Report { issues: Issue[]; stats: Stats }

export interface SplitRole { roleId: string; keys: number }
export interface Proposal { system: KeySystem; notes: string[]; splitRoles: SplitRole[] }

export interface Exposure {
  copyId: string; stamp: string; status: CopyStatus; holder: string; doors: string[]; unintended: string[]; floors: string[];
}
export interface ChamberChange { doorId: string; chamber: number; before: number[]; after: number[] }
export interface KeyChange { nodeId: string; symbol: string; before: string; after: string }
export interface RekeyPlan {
  id: string; kind: 'branch' | 'top'; title: string; summary: string; cylinders: ChamberChange[]; keys: KeyChange[];
  copiesToRecut: string[]; people: string[]; cost: number; currency: string;
}
export interface PinStack { chamber: number; shear: number[]; bottom: number; masters: number[] }
export interface DoorPinning { doorId: string; door: string; room: string; keySymbol: string; stacks: PinStack[] }
export interface Kba { tmk: number[]; progressions: number[][]; tierOfChamber: number[] }
export interface DoorAccess {
  keys: { nodeId: string; symbol: string; name: string; intended: boolean }[];
  people: { copyId: string; stamp: string; status: CopyStatus; holder: string | null }[];
  pins?: PinStack[];
}
export interface ReceiptPayload {
  v: number; receiptNo: string; organization: string; project: string; issuedAt: string; dueAt?: string | null;
  holder: string; holderTitle: string; keySymbol: string; keyName: string; copyStamp: string; doors: string[];
  terms: string; signer: string;
}
export interface ReceiptVerification { valid: boolean; trusted?: boolean | null; fingerprint: string; payload?: ReceiptPayload | null; message: string }
export interface AuditVerification { ok: boolean; entries: number; brokenAt?: number | null; head: string }
