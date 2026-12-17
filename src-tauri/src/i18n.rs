//! Словари сообщений бэкенда и подписей книги Excel.
//!
//! Три языка объявлены рядом в одной таблице, поэтому забытый перевод невозможен:
//! макрос требует ровно три литерала на ключ, а `tr` выбирает нужный по языку.
//! Азербайджанский — основной язык и язык книги Excel, поэтому он идёт первым.

use std::fmt::Display;

/// Язык интерфейса. Азербайджанский — по умолчанию.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    Az,
    Ru,
    En,
}

impl Lang {
    #[allow(dead_code)] // используется тестами полноты словаря
    pub const ALL: [Lang; 3] = [Lang::Az, Lang::Ru, Lang::En];

    /// Код языка, который хранится в настройках и приходит из интерфейса.
    pub fn code(self) -> &'static str {
        match self {
            Lang::Az => "az",
            Lang::Ru => "ru",
            Lang::En => "en",
        }
    }

    /// Разбор кода из настроек. Неизвестный код — не ошибка, а повод взять `Az`.
    pub fn from_code(code: &str) -> Option<Self> {
        match code.trim().to_ascii_lowercase().as_str() {
            "az" => Some(Lang::Az),
            "ru" => Some(Lang::Ru),
            "en" => Some(Lang::En),
            _ => None,
        }
    }
}

macro_rules! messages {
    ($( $key:ident => $az:literal, $ru:literal, $en:literal ; )*) => {
        /// Ключ сообщения. Один ключ — одна строка на трёх языках.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Key {
            $( $key, )*
        }

        impl Key {
            /// Все ключи: используется тестом полноты словаря.
            #[allow(dead_code)]
            pub const ALL: &'static [Key] = &[ $( Key::$key, )* ];
        }

        /// Строка на заданном языке.
        pub fn tr(lang: Lang, key: Key) -> &'static str {
            let row: [&'static str; 3] = match key {
                $( Key::$key => [$az, $ru, $en], )*
            };
            match lang {
                Lang::Az => row[0],
                Lang::Ru => row[1],
                Lang::En => row[2],
            }
        }
    };
}

messages! {
    // --- Валидация ввода ---------------------------------------------------
    InvalidIssuedAt =>
        "Verilmə tarixini və vaxtını düzgün göstərin",
        "Укажите корректные дату и время выдачи",
        "Enter a valid date and time of dispensing";
    FutureIssuedAt =>
        "Verilmə tarixi və vaxtı gələcəkdə ola bilməz",
        "Дата и время выдачи не могут быть в будущем",
        "The date and time of dispensing cannot be in the future";
    TemperatureNotNumber =>
        "Temperatur ədəd olmalıdır",
        "Температура должна быть числом",
        "The temperature must be a number";
    TemperatureRange =>
        "Temperatur {}–{} °C aralığında olmalıdır",
        "Температура должна быть в диапазоне {}–{} °C",
        "The temperature must be between {} and {} °C";
    QuantityPositive =>
        "Miqdar 1-dən kiçik olmayan tam ədəd olmalıdır",
        "Количество должно быть целым числом от 1",
        "The quantity must be a whole number of at least 1";
    StudentNameRequired =>
        "Ad, soyad göstərin",
        "Укажите ФИО",
        "Enter the full name";
    MedicationNameRequired =>
        "Dərmanın adını göstərin",
        "Укажите название лекарства",
        "Enter the medication name";
    MedicationRequired =>
        "Ən azı bir dərman göstərin",
        "Укажите хотя бы одно лекарство",
        "Add at least one medication";
    GradeRequired =>
        "Sinif göstərin",
        "Укажите класс",
        "Enter the grade";
    DictionaryValueRequired =>
        "Lüğət dəyərini göstərin",
        "Укажите значение справочника",
        "Enter the dictionary value";
    PeriodStartInvalid =>
        "Dövrün başlanğıc tarixini düzgün göstərin",
        "Укажите корректную начальную дату периода",
        "Enter a valid period start date";
    PeriodEndInvalid =>
        "Dövrün bitiş tarixini düzgün göstərin",
        "Укажите корректную конечную дату периода",
        "Enter a valid period end date";
    PeriodOrderInvalid =>
        "Dövrün başlanğıc tarixi bitiş tarixindən sonra ola bilməz",
        "Дата начала периода не может быть позже даты окончания",
        "The period start date cannot be later than the end date";
    PeriodStartMalformed =>
        "Dövrün başlanğıc tarixi düzgün deyil",
        "Некорректная дата начала периода",
        "Invalid period start date";
    PeriodEndMalformed =>
        "Dövrün bitiş tarixi düzgün deyil",
        "Некорректная дата окончания периода",
        "Invalid period end date";
    PeriodMalformed =>
        "Dövrün tarixi düzgün deyil",
        "Некорректная дата периода",
        "Invalid period date";
    BirthDateInvalid =>
        "Doğum tarixi düzgün deyil",
        "Некорректная дата рождения",
        "Invalid date of birth";
    BirthDateFuture =>
        "Doğum tarixi gələcəkdə ola bilməz",
        "Дата рождения не может быть в будущем",
        "Date of birth cannot be in the future";
    VaccinationNameRequired =>
        "Peyvəndin adını göstərin",
        "Укажите название прививки",
        "Enter the vaccination name";
    VaccinationDateInvalid =>
        "Peyvənd tarixi düzgün deyil",
        "Некорректная дата прививки",
        "Invalid vaccination date";
    VaccinationDateFuture =>
        "Peyvənd tarixi gələcəkdə ola bilməz",
        "Дата прививки не может быть в будущем",
        "Vaccination date cannot be in the future";

    // --- Ненайденные записи и дубли ---------------------------------------
    RecordNotFound =>
        "Qeyd tapılmadı",
        "Запись не найдена",
        "Record not found";
    StudentNotFound =>
        "Şagird tapılmadı",
        "Ученик не найден",
        "Student not found";
    MedicationNotFound =>
        "Dərman tapılmadı",
        "Лекарство не найдено",
        "Medication not found";
    DictionaryValueNotFound =>
        "Lüğət dəyəri tapılmadı",
        "Значение справочника не найдено",
        "Dictionary value not found";
    StudentExists =>
        "Bu şagird artıq lüğətdə mövcuddur",
        "Такой ученик уже существует в справочнике",
        "This student already exists in the dictionary";
    MedicationExists =>
        "Bu adda dərman artıq lüğətdə mövcuddur",
        "Лекарство с таким названием уже существует в справочнике",
        "A medication with this name already exists in the dictionary";
    ValueExistsDiagnosis =>
        "Bu dəyər artıq diaqnozlar lüğətində mövcuddur",
        "Такое значение уже существует в справочнике диагнозов",
        "This value already exists in the diagnoses dictionary";
    ValueExistsNote =>
        "Bu dəyər artıq qeydlər lüğətində mövcuddur",
        "Такое значение уже существует в справочнике примечаний",
        "This value already exists in the notes dictionary";
    ValueExistsGrade =>
        "Bu dəyər artıq siniflər lüğətində mövcuddur",
        "Такое значение уже существует в справочнике классов",
        "This value already exists in the grades dictionary";
    ValueExistsFirstAid =>
        "Bu dəyər artıq ilk yardım lüğətində mövcuddur",
        "Такое значение уже существует в справочнике первой помощи",
        "This value already exists in the first aid dictionary";
    ValueExistsIllness =>
        "Bu dəyər artıq xəstəliklər lüğətində mövcuddur",
        "Такое значение уже существует в справочнике болезней",
        "This value already exists in the illnesses dictionary";
    ValueExistsAllergy =>
        "Bu dəyər artıq allergiyalar lüğətində mövcuddur",
        "Такое значение уже существует в справочнике аллергий",
        "This value already exists in the allergies dictionary";
    ValueExistsVaccination =>
        "Bu dəyər artıq peyvəndlər lüğətində mövcuddur",
        "Такое значение уже существует в справочнике прививок",
        "This value already exists in the vaccinations dictionary";
    StudentInUse =>
        "Şagirdi silmək mümkün deyil: verilmə jurnalında əlaqəli qeydlər var",
        "Невозможно удалить ученика: есть связанные записи в журнале выдач",
        "Cannot delete the student: related dispensing records exist";
    MedicationInUse =>
        "Dərmanı silmək mümkün deyil: verilmə jurnalında əlaqəli qeydlər var",
        "Невозможно удалить лекарство: есть связанные записи в журнале выдач",
        "Cannot delete the medication: related dispensing records exist";
    ValueInUse =>
        "Dəyəri silmək mümkün deyil: o, istifadə olunur",
        "Невозможно удалить значение: оно используется",
        "Cannot delete the value: it is in use";

    // --- Доступ к базе и файлам -------------------------------------------
    DbLock =>
        "Verilənlər bazasına girişdə daxili xəta",
        "Внутренняя ошибка доступа к базе данных",
        "Internal database access error";
    StateLock =>
        "Tətbiq vəziyyətində daxili xəta",
        "Внутренняя ошибка состояния приложения",
        "Internal application state error";
    DataDirResolve =>
        "Tətbiqin məlumat qovluğunu müəyyən etmək alınmadı: {}",
        "Не удалось определить папку данных приложения: {}",
        "Could not determine the application data folder: {}";
    DataDirCreate =>
        "{} qovluğunu yaratmaq alınmadı: {}",
        "Не удалось создать папку данных приложения {}: {}",
        "Could not create the application data folder {}: {}";
    DbOpen =>
        "{} verilənlər bazasını açmaq alınmadı: {}",
        "Не удалось открыть базу данных {}: {}",
        "Could not open the database {}: {}";
    DbPrepare =>
        "Verilənlər bazasını hazırlamaq alınmadı: {}",
        "Не удалось подготовить базу данных: {}",
        "Could not prepare the database: {}";
    BackupCreate =>
        "{} ehtiyat nüsxəsini yaratmaq alınmadı: {}",
        "Не удалось создать резервную копию {}: {}",
        "Could not create the backup {}: {}";
    SchemaFromFuture =>
        "Verilənlər bazası tətbiqin daha yeni versiyası tərəfindən yaradılıb. Tətbiqi yeniləyin.",
        "База данных создана более новой версией приложения. Обновите приложение.",
        "The database was created by a newer version. Please update the app.";
    MigrationFailed =>
        "Verilənlər bazasının sxemini yeniləmək alınmadı: {}",
        "Не удалось обновить схему базы данных: {}",
        "Could not upgrade the database schema: {}";

    // --- Настройки --------------------------------------------------------
    SettingsWriteFailed =>
        "Dil seçimini yadda saxlamaq alınmadı: {}",
        "Не удалось сохранить выбор языка: {}",
        "Could not save the language choice: {}";

    // --- Журнал выдач: чтение и запись ------------------------------------
    ErrReadMedications =>
        "Dərmanları oxumaq üçün sorğu hazırlamaq alınmadı: {}",
        "Не удалось подготовить чтение лекарств: {}",
        "Could not prepare the medication query: {}";
    ErrReadMedicationNames =>
        "Dərmanları oxumaq alınmadı: {}",
        "Не удалось прочитать лекарства: {}",
        "Could not read the medications: {}";
    ErrClearMedications =>
        "Dərman dəstini təmizləmək alınmadı: {}",
        "Не удалось очистить набор лекарств: {}",
        "Could not clear the medication set: {}";
    ErrSaveMedication =>
        "Dərmanı yadda saxlamaq alınmadı: {}",
        "Не удалось сохранить лекарство: {}",
        "Could not save the medication: {}";
    ErrReadFirstAid =>
        "İlk yardımı oxumaq üçün sorğu hazırlamaq alınmadı: {}",
        "Не удалось подготовить чтение первой помощи: {}",
        "Could not prepare the first aid query: {}";
    ErrReadFirstAidValues =>
        "İlk yardımı oxumaq alınmadı: {}",
        "Не удалось прочитать первую помощь: {}",
        "Could not read the first aid values: {}";
    ErrClearFirstAid =>
        "İlk yardım dəstini təmizləmək alınmadı: {}",
        "Не удалось очистить первую помощь: {}",
        "Could not clear the first aid set: {}";
    ErrSaveFirstAid =>
        "İlk yardımı yadda saxlamaq alınmadı: {}",
        "Не удалось сохранить первую помощь: {}",
        "Could not save the first aid values: {}";
    ErrReadRecord =>
        "Qeydi oxumaq alınmadı: {}",
        "Не удалось прочитать запись: {}",
        "Could not read the record: {}";
    ErrSaveStudent =>
        "Şagirdi yadda saxlamaq alınmadı: {}",
        "Не удалось сохранить ученика: {}",
        "Could not save the student: {}";
    ErrFindStudent =>
        "Şagirdi lüğətdə tapmaq alınmadı: {}",
        "Не удалось найти ученика в справочнике: {}",
        "Could not find the student in the dictionary: {}";
    ErrSaveStudentCard =>
        "Şagird kartını yadda saxlamaq alınmadı: {}",
        "Не удалось сохранить карточку ученика: {}",
        "Could not save the student card: {}";
    ErrFindMedication =>
        "Dərmanı lüğətdə tapmaq alınmadı: {}",
        "Не удалось найти лекарство в справочнике: {}",
        "Could not find the medication in the dictionary: {}";
    ErrBeginTransaction =>
        "Tranzaksiyanı başlatmaq alınmadı: {}",
        "Не удалось начать транзакцию: {}",
        "Could not begin the transaction: {}";
    ErrSaveDispensing =>
        "Verilməni yadda saxlamaq alınmadı: {}",
        "Не удалось сохранить выдачу: {}",
        "Could not save the dispensing record: {}";
    ErrCommitTransaction =>
        "Tranzaksiyanı təsdiqləmək alınmadı: {}",
        "Не удалось зафиксировать транзакцию: {}",
        "Could not commit the transaction: {}";
    ErrUpdateRecord =>
        "Qeydi yeniləmək alınmadı: {}",
        "Не удалось обновить запись: {}",
        "Could not update the record: {}";
    ErrDeleteRecord =>
        "Qeydi silmək alınmadı: {}",
        "Не удалось удалить запись: {}",
        "Could not delete the record: {}";
    ErrPrepareJournal =>
        "Jurnal sorğusunu hazırlamaq alınmadı: {}",
        "Не удалось подготовить запрос журнала: {}",
        "Could not prepare the journal query: {}";
    ErrReadJournal =>
        "Jurnalı oxumaq alınmadı: {}",
        "Не удалось прочитать журнал: {}",
        "Could not read the journal: {}";
    ErrCountRecords =>
        "Qeydləri saymaq alınmadı: {}",
        "Не удалось посчитать записи: {}",
        "Could not count the records: {}";
    ErrPrepareStudentSearch =>
        "Şagird axtarışını hazırlamaq alınmadı: {}",
        "Не удалось подготовить поиск учеников: {}",
        "Could not prepare the student search: {}";
    ErrRunStudentSearch =>
        "Şagird axtarışını icra etmək alınmadı: {}",
        "Не удалось выполнить поиск учеников: {}",
        "Could not run the student search: {}";
    ErrPrepareMedicationSearch =>
        "Dərman axtarışını hazırlamaq alınmadı: {}",
        "Не удалось подготовить поиск лекарств: {}",
        "Could not prepare the medication search: {}";
    ErrRunMedicationSearch =>
        "Dərman axtarışını icra etmək alınmadı: {}",
        "Не удалось выполнить поиск лекарств: {}",
        "Could not run the medication search: {}";
    ErrPrepareStudentList =>
        "Şagird siyahısını hazırlamaq alınmadı: {}",
        "Не удалось подготовить список учеников: {}",
        "Could not prepare the student list: {}";
    ErrReadStudentDictionary =>
        "Şagird lüğətini oxumaq alınmadı: {}",
        "Не удалось прочитать справочник учеников: {}",
        "Could not read the student dictionary: {}";
    ErrReadStudent =>
        "Şagirdi oxumaq alınmadı: {}",
        "Не удалось прочитать ученика: {}",
        "Could not read the student: {}";
    ErrReadStudentCard =>
        "Şagird kartını oxumaq alınmadı: {}",
        "Не удалось прочитать карточку ученика: {}",
        "Could not read the student card: {}";
    ErrCheckUnique =>
        "Unikallığı yoxlamaq alınmadı: {}",
        "Не удалось проверить уникальность: {}",
        "Could not check uniqueness: {}";
    ErrRenameStudent =>
        "Şagirdin adını dəyişmək alınmadı: {}",
        "Не удалось переименовать ученика: {}",
        "Could not rename the student: {}";
    ErrDeleteStudent =>
        "Şagirdi silmək alınmadı: {}",
        "Не удалось удалить ученика: {}",
        "Could not delete the student: {}";
    ErrPrepareMedicationList =>
        "Dərman siyahısını hazırlamaq alınmadı: {}",
        "Не удалось подготовить список лекарств: {}",
        "Could not prepare the medication list: {}";
    ErrReadMedicationDictionary =>
        "Dərman lüğətini oxumaq alınmadı: {}",
        "Не удалось прочитать справочник лекарств: {}",
        "Could not read the medication dictionary: {}";
    ErrReadMedication =>
        "Dərmanı oxumaq alınmadı: {}",
        "Не удалось прочитать лекарство: {}",
        "Could not read the medication: {}";
    ErrRenameMedication =>
        "Dərmanın adını dəyişmək alınmadı: {}",
        "Не удалось переименовать лекарство: {}",
        "Could not rename the medication: {}";
    ErrDeleteMedication =>
        "Dərmanı silmək alınmadı: {}",
        "Не удалось удалить лекарство: {}",
        "Could not delete the medication: {}";

    // --- Справочники ------------------------------------------------------
    ErrSaveDictValue =>
        "Lüğət dəyərini yadda saxlamaq alınmadı: {}",
        "Не удалось сохранить значение справочника: {}",
        "Could not save the dictionary value: {}";
    ErrFindDictValue =>
        "Lüğət dəyərini tapmaq alınmadı: {}",
        "Не удалось найти значение справочника: {}",
        "Could not find the dictionary value: {}";
    ErrPrepareDictSearch =>
        "Lüğət axtarışını hazırlamaq alınmadı: {}",
        "Не удалось подготовить поиск справочника: {}",
        "Could not prepare the dictionary search: {}";
    ErrRunDictSearch =>
        "Lüğət axtarışını icra etmək alınmadı: {}",
        "Не удалось выполнить поиск справочника: {}",
        "Could not run the dictionary search: {}";
    ErrPrepareDictList =>
        "Lüğət siyahısını hazırlamaq alınmadı: {}",
        "Не удалось подготовить список справочника: {}",
        "Could not prepare the dictionary list: {}";
    ErrReadDictionary =>
        "Lüğəti oxumaq alınmadı: {}",
        "Не удалось прочитать справочник: {}",
        "Could not read the dictionary: {}";
    ErrReadDictValue =>
        "Lüğət dəyərini oxumaq alınmadı: {}",
        "Не удалось прочитать значение справочника: {}",
        "Could not read the dictionary value: {}";
    ErrRenameDictValue =>
        "Dəyərin adını dəyişmək alınmadı: {}",
        "Не удалось переименовать значение: {}",
        "Could not rename the value: {}";
    ErrDeleteDictValue =>
        "Dəyəri silmək alınmadı: {}",
        "Не удалось удалить значение: {}",
        "Could not delete the value: {}";

    // --- Отчёты -----------------------------------------------------------
    ErrCalcKpi =>
        "Göstəriciləri hesablamaq alınmadı: {}",
        "Не удалось рассчитать показатели: {}",
        "Could not calculate the metrics: {}";
    ErrPrepareMedicationReport =>
        "Dərman hesabatını hazırlamaq alınmadı: {}",
        "Не удалось подготовить отчёт по лекарствам: {}",
        "Could not prepare the medication report: {}";
    ErrCalcMedicationReport =>
        "Dərman hesabatını hesablamaq alınmadı: {}",
        "Не удалось рассчитать отчёт по лекарствам: {}",
        "Could not calculate the medication report: {}";
    ErrPrepareStudentReport =>
        "Şagird hesabatını hazırlamaq alınmadı: {}",
        "Не удалось подготовить отчёт по ученикам: {}",
        "Could not prepare the student report: {}";
    ErrCalcStudentReport =>
        "Şagird hesabatını hesablamaq alınmadı: {}",
        "Не удалось рассчитать отчёт по ученикам: {}",
        "Could not calculate the student report: {}";
    ErrPrepareGradeReport =>
        "Sinif hesabatını hazırlamaq alınmadı: {}",
        "Не удалось подготовить отчёт по классам: {}",
        "Could not prepare the grade report: {}";
    ErrCalcGradeReport =>
        "Sinif hesabatını hesablamaq alınmadı: {}",
        "Не удалось рассчитать отчёт по классам: {}",
        "Could not calculate the grade report: {}";
    ErrPrepareDiagnosisReport =>
        "Diaqnoz hesabatını hazırlamaq alınmadı: {}",
        "Не удалось подготовить отчёт по диагнозам: {}",
        "Could not prepare the diagnosis report: {}";
    ErrCalcDiagnosisReport =>
        "Diaqnoz hesabatını hesablamaq alınmadı: {}",
        "Не удалось рассчитать отчёт по диагнозам: {}",
        "Could not calculate the diagnosis report: {}";
    ErrPrepareFirstAidReport =>
        "İlk yardım hesabatını hazırlamaq alınmadı: {}",
        "Не удалось подготовить отчёт по первой помощи: {}",
        "Could not prepare the first aid report: {}";
    ErrCalcFirstAidReport =>
        "İlk yardım hesabatını hesablamaq alınmadı: {}",
        "Не удалось рассчитать отчёт по первой помощи: {}",
        "Could not calculate the first aid report: {}";
    ErrPrepareTemperatureReport =>
        "Temperatur hesabatını hazırlamaq alınmadı: {}",
        "Не удалось подготовить отчёт по температуре: {}",
        "Could not prepare the temperature report: {}";
    ErrCalcTemperatureReport =>
        "Temperatur hesabatını hesablamaq alınmadı: {}",
        "Не удалось рассчитать отчёт по температуре: {}",
        "Could not calculate the temperature report: {}";
    ErrPrepareDynamics =>
        "Dinamikanı hazırlamaq alınmadı: {}",
        "Не удалось подготовить динамику: {}",
        "Could not prepare the dynamics: {}";
    ErrCalcDynamics =>
        "Dinamikanı hesablamaq alınmadı: {}",
        "Не удалось рассчитать динамику: {}",
        "Could not calculate the dynamics: {}";
    ErrPrepareDayActivity =>
        "Günlük aktivliyi hazırlamaq alınmadı: {}",
        "Не удалось подготовить активность по дням: {}",
        "Could not prepare the daily activity: {}";
    ErrCalcDayActivity =>
        "Günlük aktivliyi hesablamaq alınmadı: {}",
        "Не удалось рассчитать активность по дням: {}",
        "Could not calculate the daily activity: {}";
    ErrPrepareHourActivity =>
        "Saatlıq aktivliyi hazırlamaq alınmadı: {}",
        "Не удалось подготовить активность по часам: {}",
        "Could not prepare the hourly activity: {}";
    ErrCalcHourActivity =>
        "Saatlıq aktivliyi hesablamaq alınmadı: {}",
        "Не удалось рассчитать активность по часам: {}",
        "Could not calculate the hourly activity: {}";
    ErrPrepareExportJournal =>
        "Jurnalı ixrac üçün hazırlamaq alınmadı: {}",
        "Не удалось подготовить журнал для экспорта: {}",
        "Could not prepare the journal for export: {}";
    ErrReadExportJournal =>
        "Jurnalı ixrac üçün oxumaq alınmadı: {}",
        "Не удалось прочитать журнал для экспорта: {}",
        "Could not read the journal for export: {}";
    MissingValue =>
        "Göstərilməyib",
        "Не указан",
        "Not specified";

    // --- Подписи срезов ----------------------------------------------------
    TemperatureNotMeasured =>
        "Ölçülməyib",
        "Не измерялась",
        "Not measured";
    TemperatureBelow =>
        "36.0-dan az",
        "Менее 36.0",
        "Below 36.0";
    TemperatureHigh =>
        "39.0 və yuxarı",
        "39.0 и выше",
        "39.0 and above";
    WeekdayMon => "B.e", "Пн", "Mon";
    WeekdayTue => "Ç.a", "Вт", "Tue";
    WeekdayWed => "Ç", "Ср", "Wed";
    WeekdayThu => "C.a", "Чт", "Thu";
    WeekdayFri => "C", "Пт", "Fri";
    WeekdaySat => "Ş", "Сб", "Sat";
    WeekdaySun => "B", "Вс", "Sun";

    // --- Книга Excel -------------------------------------------------------
    SheetJournal =>
        "Siyahı", "Журнал выдачи", "Dispensing log";
    ColNumber => "№", "№", "No.";
    ColIssuedAt =>
        "Verilmə tarixi və vaxtı", "Дата и время выдачи", "Date and time";
    ColFullName =>
        "Ad, soyad", "ФИО", "Full name";
    ColMedication =>
        "Dərman", "Лекарство", "Medication";
    ColQuantity =>
        "Miqdar (ədəd)", "Количество (шт.)", "Quantity (pcs)";
    ColGrade =>
        "Sinif", "Класс", "Grade";
    ColTemperature =>
        "Temperatur (°C)", "Температура (°C)", "Temperature (°C)";
    ColFirstAid =>
        "İlk yardım", "Первая помощь", "First aid";
    ColDiagnosis =>
        "Diaqnoz", "Диагноз", "Diagnosis";
    ColSentHome =>
        "Evə göndərildi", "Домой", "Sent home";
    Yes => "Bəli", "Да", "Yes";
    No => "Xeyr", "Нет", "No";
    Total => "Cəmi", "Итого", "Total";
    XlsxFileBusy =>
        "Faylı yadda saxlamaq alınmadı: fayl başqa proqram tərəfindən istifadə olunur və ya yazmaq üçün əlçatmazdır",
        "Не удалось сохранить файл: он занят другим приложением или недоступен для записи",
        "Could not save the file: it is locked by another application or not writable";
    XlsxSaveFailed =>
        "Faylı yadda saxlamaq alınmadı: {}",
        "Не удалось сохранить файл: {}",
        "Could not save the file: {}";
    XlsxBuildFailed =>
        "Excel faylını yaratmaq alınmadı: {}",
        "Не удалось сформировать файл Excel: {}",
        "Could not build the Excel file: {}";
}

/// Подставляет первый аргумент в первое вхождение `{}`.
pub fn tr1(lang: Lang, key: Key, arg: impl Display) -> String {
    tr(lang, key).replacen("{}", &arg.to_string(), 1)
}

/// Подставляет два аргумента в два вхождения `{}` по порядку.
pub fn tr2(lang: Lang, key: Key, first: impl Display, second: impl Display) -> String {
    let once = tr(lang, key).replacen("{}", &first.to_string(), 1);
    once.replacen("{}", &second.to_string(), 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_has_all_three_languages() {
        for &key in Key::ALL {
            for lang in Lang::ALL {
                let text = tr(lang, key);
                assert!(!text.trim().is_empty(), "{key:?} пуст в {lang:?}");
            }
        }
    }

    #[test]
    fn azerbaijani_and_english_have_no_cyrillic() {
        for &key in Key::ALL {
            for lang in [Lang::Az, Lang::En] {
                let text = tr(lang, key);
                assert!(
                    !text.chars().any(|c| ('\u{0400}'..='\u{04FF}').contains(&c)),
                    "{key:?} в {lang:?} содержит кириллицу: {text}"
                );
            }
        }
    }

    #[test]
    fn placeholders_match_across_languages() {
        for &key in Key::ALL {
            let expected = tr(Lang::Az, key).matches("{}").count();
            for lang in Lang::ALL {
                assert_eq!(
                    tr(lang, key).matches("{}").count(),
                    expected,
                    "разное число подстановок у {key:?} в {lang:?}"
                );
            }
        }
    }

    #[test]
    fn language_codes_round_trip() {
        for lang in Lang::ALL {
            assert_eq!(Lang::from_code(lang.code()), Some(lang));
        }
        assert_eq!(Lang::from_code("AZ"), Some(Lang::Az));
        assert_eq!(Lang::from_code("de"), None);
        assert_eq!(Lang::from_code(""), None);
        assert_eq!(Lang::default(), Lang::Az);
    }
}
