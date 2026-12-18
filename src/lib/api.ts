import { invoke } from "@tauri-apps/api/core";

export type ReportDateRange =
  | { kind: "all_time" }
  | { kind: "today" }
  | { kind: "last_7_days" }
  | { kind: "last_30_days" }
  | { kind: "custom"; from_date: string; to_date: string };

export interface CreateMedicationLine {
  medication_name: string;
  quantity: number;
}

export interface MedicationLine {
  medication_id: number;
  name: string;
  quantity: number;
}

export interface CreateDispensingInput {
  full_name: string;
  issued_at: string;
  medications: CreateMedicationLine[];
  diagnosis?: string | null;
  note?: string | null;
  grade: string;
  temperature?: number | null;
  sent_home?: boolean;
  first_aid?: string[];
}

export interface DispensingRecord {
  id: number;
  student_id: number;
  full_name: string;
  issued_at: string;
  medications: MedicationLine[];
  total_quantity: number;
  diagnosis_name: string | null;
  note_name: string | null;
  grade_name: string;
  temperature: number | null;
  sent_home: boolean;
  first_aid: string[];
  created_at: string;
  updated_at: string;
}

export interface DispensingFilter {
  search?: string;
  sent_home?: boolean;
  student_id?: number;
  limit?: number;
  offset?: number;
}

export interface DispensingListResponse {
  items: DispensingRecord[];
  total: number;
}

export interface StudentSummary {
  id: number;
  full_name: string;
  dispensing_count: number;
  total_quantity: number;
  created_at: string;
}

export interface StudentCard {
  student_id: number;
  full_name: string;
  birth_date: string | null;
  grade_name: string | null;
  comment: string | null;
  illnesses: string[];
  allergies: string[];
  vaccinations: StudentVaccination[];
}

export interface StudentVaccination {
  name: string;
  performed_on: string | null;
}

export interface SaveStudentCardInput {
  full_name: string;
  birth_date?: string | null;
  grade?: string;
  comment?: string | null;
  illnesses?: string[];
  allergies?: string[];
  vaccinations?: StudentVaccination[];
}

export interface MedicationSummary {
  id: number;
  name: string;
  dispensing_count: number;
  total_quantity: number;
  created_at: string;
}

export interface Kpi {
  total_quantity: number;
  visit_count: number;
  unique_students: number;
  unique_medications: number;
  sent_home_count: number;
  fever_count: number;
}

export interface TopMedication {
  medication_id: number;
  name: string;
  total_quantity: number;
  visit_count: number;
}

export interface TopStudent {
  student_id: number;
  full_name: string;
  total_quantity: number;
  visit_count: number;
}

/** Срез с двумя метриками: штуки и визиты. */
export interface QuantitySlice {
  name: string;
  total_quantity: number;
  visit_count: number;
}

/** Срез только по визитам: у первой помощи нет количества. */
export interface VisitSlice {
  name: string;
  visit_count: number;
}

export interface TemperatureBucket {
  key: string;
  label: string;
  visit_count: number;
}

export interface DynamicsPoint {
  label: string;
  key: string;
  total_quantity: number;
  visit_count: number;
  sent_home_count: number;
}

export interface WeekdayPoint {
  day_label: string;
  total_quantity: number;
  visit_count: number;
}

export interface HourPoint {
  hour_label: string;
  total_quantity: number;
  visit_count: number;
}

export interface ReportPayload {
  kpi: Kpi;
  medications: TopMedication[];
  students: TopStudent[];
  grades: QuantitySlice[];
  diagnoses: QuantitySlice[];
  first_aid: VisitSlice[];
  temperature: TemperatureBucket[];
  dynamics_granularity: "day" | "month";
  dynamics: DynamicsPoint[];
  weekday_activity: WeekdayPoint[];
  hour_activity: HourPoint[];
}

export type DictKind =
  | "diagnosis"
  | "note"
  | "grade"
  | "first_aid"
  | "illness"
  | "allergy"
  | "vaccination";

export interface DictionaryRow {
  id: number;
  name: string;
  usage_count: number;
  created_at: string;
}

export interface ExportResult {
  file_path: string;
  exported_rows: number;
}

export const searchStudents = (query: string) =>
  invoke<string[]>("search_students", { query });

export const searchMedications = (query: string) =>
  invoke<string[]>("search_medications", { query });

export const createDispensing = (input: CreateDispensingInput) =>
  invoke<DispensingRecord>("create_dispensing", { input });

export const updateDispensing = (id: number, input: CreateDispensingInput) =>
  invoke<DispensingRecord>("update_dispensing", { id, input });

export const listDispensings = (filter: DispensingFilter) =>
  invoke<DispensingListResponse>("list_dispensings", { filter });

export const deleteDispensing = (id: number) =>
  invoke<void>("delete_dispensing", { id });

export const listStudents = (search?: string) =>
  invoke<StudentSummary[]>("list_students", { search: search || null });

export const updateStudent = (id: number, fullName: string) =>
  invoke<StudentSummary>("update_student", { id, fullName });

export const deleteStudent = (id: number) => invoke<void>("delete_student", { id });

export const createStudent = (input: SaveStudentCardInput) =>
  invoke<StudentCard>("create_student", { input });

export const getStudentCard = (studentId: number) =>
  invoke<StudentCard>("get_student_card", { studentId });

export const updateStudentCard = (studentId: number, input: SaveStudentCardInput) =>
  invoke<StudentCard>("update_student_card", { studentId, input });

export const listStudentCards = (search?: string) =>
  invoke<StudentCard[]>("list_student_cards", { search: search || null });

export const findStudentCard = (fullName: string) =>
  invoke<StudentCard | null>("find_student_card", { fullName });

export const listMedications = (search?: string) =>
  invoke<MedicationSummary[]>("list_medications", { search: search || null });

export const updateMedication = (id: number, name: string) =>
  invoke<MedicationSummary>("update_medication", { id, name });

export const deleteMedication = (id: number) =>
  invoke<void>("delete_medication", { id });

export const searchDictionary = (kind: DictKind, query: string) =>
  invoke<string[]>("search_dictionary", { kind, query });

export const listDictionary = (kind: DictKind) =>
  invoke<DictionaryRow[]>("list_dictionary", { kind });

export const renameDictionaryEntry = (kind: DictKind, id: number, name: string) =>
  invoke<DictionaryRow>("rename_dictionary_entry", { kind, id, name });

export const deleteDictionaryEntry = (kind: DictKind, id: number) =>
  invoke<void>("delete_dictionary_entry", { kind, id });

export const getReportData = (range: ReportDateRange) =>
  invoke<ReportPayload>("get_report_data", { range });

export const exportToExcel = (range: ReportDateRange, filePath: string) =>
  invoke<ExportResult>("export_to_excel", { range, filePath });

export type SettingsState = "ok" | "missing" | "invalid";

export interface SettingsSnapshot {
  language: string;
  settings_state: SettingsState;
}

export const getSettings = () => invoke<SettingsSnapshot>("get_settings");

export const setLanguage = (language: string) =>
  invoke<SettingsSnapshot>("set_language", { language });

/** Копия базы перед установкой обновления; возвращает путь к файлу копии. */
export const backupDatabase = () => invoke<string>("backup_database");
