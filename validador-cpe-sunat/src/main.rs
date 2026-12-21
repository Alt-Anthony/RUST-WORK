mod models;
mod sunat;

use axum::{
    extract::{Multipart, State},
    http::{header, StatusCode},
    response::{Html, IntoResponse, Json},
    routing::{get, post},
    Router,
};
use calamine::{open_workbook_from_rs, Reader, Xlsx};
use chrono::{Duration, NaiveDate};
use models::{FacturaInput, Proveedor, ResultadoValidacion};
use reqwest::Client;
use std::{collections::HashMap, env, fs, io::Cursor, sync::Arc};

struct AppState {
    client: Client,
    ruc_receptor: String,
}

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();

    let ruc_receptor = env::var("SUNAT_RUC_RECEPTOR").unwrap_or_else(|_| "20123456789".into());
    let port = env::var("PORT").unwrap_or_else(|_| "3000".into());

    let state = Arc::new(AppState {
        client: Client::new(),
        ruc_receptor,
    });

    let app = Router::new()
        .route("/", get(servir_ui))
        .route("/api/config", get(obtener_config))
        .route(
            "/api/proveedores",
            get(listar_proveedores).post(guardar_proveedor),
        )
        .route("/api/validar", post(validar_individual))
        .route("/api/validar-archivo", post(validar_archivo))
        .with_state(state);

    let addr = format!("0.0.0.0:{port}");
    println!("Validador CPE SUNAT corriendo en http://{addr}");
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn servir_ui() -> Html<&'static str> {
    Html(include_str!("index.html"))
}

async fn obtener_config(State(state): State<Arc<AppState>>) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "ruc_receptor": state.ruc_receptor,
        "tipo_comprobante": "01 - FACTURA ELECTRÓNICA"
    }))
}

async fn listar_proveedores() -> Json<Vec<Proveedor>> {
    let content = fs::read_to_string("proveedores.json").unwrap_or_else(|_| "[]".into());
    let list: Vec<Proveedor> = serde_json::from_str(&content).unwrap_or_default();
    Json(list)
}

async fn guardar_proveedor(Json(nuevo): Json<Proveedor>) -> impl IntoResponse {
    if !sunat::validar_ruc_modulo11(&nuevo.ruc) {
        return (StatusCode::BAD_REQUEST, "RUC inválido (Módulo 11)").into_response();
    }
    let content = fs::read_to_string("proveedores.json").unwrap_or_else(|_| "[]".into());
    let mut list: Vec<Proveedor> = serde_json::from_str(&content).unwrap_or_default();
    list.retain(|p| p.ruc != nuevo.ruc);
    list.push(nuevo);
    let _ = fs::write(
        "proveedores.json",
        serde_json::to_string_pretty(&list).unwrap(),
    );
    (StatusCode::OK, Json(list)).into_response()
}

async fn validar_individual(
    State(state): State<Arc<AppState>>,
    Json(factura): Json<FacturaInput>,
) -> impl IntoResponse {
    let token = match sunat::obtener_token(&state.client).await {
        Ok(t) => t,
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e).into_response(),
    };
    let res = sunat::consultar_factura(&state.client, &token, &state.ruc_receptor, &factura).await;
    (StatusCode::OK, Json(res)).into_response()
}

async fn validar_archivo(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> impl IntoResponse {
    let mut facturas: Vec<FacturaInput> = Vec::new();
    while let Some(field) = multipart.next_field().await.unwrap_or(None) {
        let filename = field.file_name().unwrap_or("").to_lowercase();
        let bytes = match field.bytes().await {
            Ok(b) => b,
            Err(_) => continue,
        };

        if filename.ends_with(".csv") {
            let mut rdr = csv::Reader::from_reader(Cursor::new(bytes));
            for result in rdr.deserialize::<FacturaInput>().flatten() {
                facturas.push(result);
            }
        } else if filename.ends_with(".xlsx") {
            if let Ok(mut wb) = open_workbook_from_rs::<Xlsx<_>, _>(Cursor::new(bytes)) {
                if let Some(Ok(range)) = wb.worksheet_range_at(0) {
                    for row in range.rows().skip(1) {
                        if row.len() >= 5 {
                            facturas.push(FacturaInput {
                                ruc_emisor: row[0].to_string().trim().to_string(),
                                nombre_emisor: None,
                                serie: row[1].to_string().trim().to_string(),
                                numero: row[2].to_string().trim().to_string(),
                                fecha_emision: formatear_fecha_excel(&row[3].to_string()),
                                monto: row[4].to_string().replace(',', "").parse().unwrap_or(0.0),
                            });
                        }
                    }
                }
            }
        }
    }

    if facturas.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            "No se encontraron filas válidas. Columnas esperadas: ruc_emisor, serie, numero, fecha_emision, monto",
        )
            .into_response();
    }

    let token = match sunat::obtener_token(&state.client).await {
        Ok(t) => t,
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e).into_response(),
    };
    let prov_content = fs::read_to_string("proveedores.json").unwrap_or_else(|_| "[]".into());
    let prov_map: HashMap<String, String> = serde_json::from_str::<Vec<Proveedor>>(&prov_content)
        .unwrap_or_default()
        .into_iter()
        .map(|p| (p.ruc, p.nombre))
        .collect();

    let mut resultados: Vec<ResultadoValidacion> = Vec::new();
    for mut f in facturas {
        if f.nombre_emisor.is_none() {
            f.nombre_emisor = prov_map.get(&f.ruc_emisor).cloned();
        }
        let res = sunat::consultar_factura(&state.client, &token, &state.ruc_receptor, &f).await;
        resultados.push(res);
    }
    // Genera CSV de salida automáticamente
    let mut wtr = csv::Writer::from_writer(vec![]);
    for r in &resultados {
        let _ = wtr.serialize(r);
    }
    let csv_data = wtr.into_inner().unwrap_or_default();

    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"reporte_validacion.csv\"",
            ),
        ],
        csv_data,
    )
        .into_response()
}

fn formatear_fecha_excel(valor: &str) -> String {
    let s = valor.trim();
    if s.contains('/') {
        return s.to_string();
    }
    if let Ok(serial) = s.parse::<f64>() {
        if let Some(base) = NaiveDate::from_ymd_opt(1899, 12, 30) {
            let fecha = base + Duration::days(serial.trunc() as i64);
            return fecha.format("%d/%m/%Y").to_string();
        }
    }
    s.to_string()
}
