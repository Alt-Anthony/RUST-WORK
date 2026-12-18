use crate::models::{
    FacturaInput, ResultadoValidacion, SunatConsultaRequest, SunatConsultaResponse, TokenResponse,
};
use reqwest::Client;
use std::env;

pub async fn obtener_token(client: &Client) -> Result<String, String> {
    let client_id = env::var("SUNAT_CLIENT_ID").unwrap_or_default();
    let client_secret = env::var("SUNAT_CLIENT_SECRET").unwrap_or_default();

    if client_id.is_empty() || client_id == "tu_client_id_aqui" {
        return Err("Falta configurar SUNAT_CLIENT_ID y SUNAT_CLIENT_SECRET en .env".into());
    }

    let url = format!(
        "https://api-seguridad.sunat.gob.pe/v1/clientesextranet/{}/oauth2/token/",
        client_id
    );

    let params = [
        ("grant_type", "client_credentials"),
        ("scope", "https://api.sunat.gob.pe/v1/contribuyente/contribuyentes"),
        ("client_id", client_id.as_str()),
        ("client_secret", client_secret.as_str()),
    ];

    let resp = client
        .post(&url)
        .form(&params)
        .send()
        .await
        .map_err(|e| format!("Error de red al autenticar: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("SUNAT rechazó autenticación (HTTP {})", resp.status()));
    }

    let token: TokenResponse = resp
        .json()
        .await
        .map_err(|e| format!("Error leyendo token JSON: {e}"))?;

    Ok(token.access_token)
}

pub fn validar_ruc_modulo11(ruc: &str) -> bool {
    if ruc.len() != 11 || !ruc.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    let pesos = [5, 4, 3, 2, 7, 6, 5, 4, 3, 2];
    let digitos: Vec<u32> = ruc.chars().map(|c| c.to_digit(10).unwrap()).collect();
    let suma: u32 = digitos.iter().take(10).zip(pesos.iter()).map(|(d, p)| d * p).sum();
    let mut check = 11 - (suma % 11);
    if check == 10 {
        check = 0;
    } else if check == 11 {
        check = 1;
    }
    check == digitos[10]
}

fn traducir_estado_cp(codigo: Option<&str>) -> String {
    match codigo.unwrap_or("") {
        "0" => "NO EXISTE",
        "1" => "ACEPTADO",
        "2" => "ANULADO",
        "3" => "AUTORIZADO",
        "4" => "NO AUTORIZADO",
        _ => "DESCONOCIDO",
    }
    .to_string()
}

pub async fn consultar_factura(
    client: &Client,
    token: &str,
    ruc_receptor: &str,
    f: &FacturaInput,
) -> ResultadoValidacion {
    let nombre = f.nombre_emisor.clone().unwrap_or_else(|| f.ruc_emisor.clone());

    if !validar_ruc_modulo11(&f.ruc_emisor) {
        return ResultadoValidacion {
            ruc_emisor: f.ruc_emisor.clone(),
            nombre_emisor: nombre,
            serie: f.serie.clone(),
            numero: f.numero.clone(),
            fecha_emision: f.fecha_emision.clone(),
            monto: f.monto,
            estado_cp: "ERROR LOCAL".into(),
            estado_ruc: "-".into(),
            condicion_domicilio: "-".into(),
            valido: false,
            observaciones: "RUC Emisor inválido (falló Módulo 11)".into(),
        };
    }

    let url = format!(
        "https://api.sunat.gob.pe/v1/contribuyente/contribuyentes/{}/validarcomprobante",
        ruc_receptor
    );

    let body = SunatConsultaRequest {
        num_ruc: f.ruc_emisor.clone(),
        cod_comp: "01".to_string(), // Fijo: Factura Electrónica
        numero_serie: f.serie.to_uppercase(),
        numero: f.numero.trim_start_matches('0').to_string(),
        fecha_emision: f.fecha_emision.clone(),
        monto: format!("{:.2}", f.monto),
    };

    let resp = client
        .post(&url)
        .bearer_auth(token)
        .json(&body)
        .send()
        .await;

    match resp {
        Ok(r) if r.status().is_success() => match r.json::<SunatConsultaResponse>().await {
            Ok(parsed) => {
                if let Some(data) = parsed.data {
                    let estado_cp = traducir_estado_cp(data.estado_cp.as_deref());
                    let valido = data.estado_cp.as_deref() == Some("1");
                    let obs = data
                        .observaciones
                        .unwrap_or_default()
                        .join("; ");
                    ResultadoValidacion {
                        ruc_emisor: f.ruc_emisor.clone(),
                        nombre_emisor: nombre,
                        serie: f.serie.to_uppercase(),
                        numero: f.numero.clone(),
                        fecha_emision: f.fecha_emision.clone(),
                        monto: f.monto,
                        estado_cp,
                        estado_ruc: data.estado_ruc.unwrap_or_else(|| "-".into()),
                        condicion_domicilio: data.cond_domi_ruc.unwrap_or_else(|| "-".into()),
                        valido,
                        observaciones: if obs.is_empty() { "OK".into() } else { obs },
                    }
                } else {
                    ResultadoValidacion {
                        ruc_emisor: f.ruc_emisor.clone(),
                        nombre_emisor: nombre,
                        serie: f.serie.clone(),
                        numero: f.numero.clone(),
                        fecha_emision: f.fecha_emision.clone(),
                        monto: f.monto,
                        estado_cp: "SIN DATOS".into(),
                        estado_ruc: "-".into(),
                        condicion_domicilio: "-".into(),
                        valido: false,
                        observaciones: parsed.message.unwrap_or_else(|| "Sin respuesta de SUNAT".into()),
                    }
                }
            }
            Err(e) => ResultadoValidacion {
                ruc_emisor: f.ruc_emisor.clone(),
                nombre_emisor: nombre,
                serie: f.serie.clone(),
                numero: f.numero.clone(),
                fecha_emision: f.fecha_emision.clone(),
                monto: f.monto,
                estado_cp: "ERROR JSON".into(),
                estado_ruc: "-".into(),
                condicion_domicilio: "-".into(),
                valido: false,
                observaciones: format!("No se pudo leer respuesta: {e}"),
            },
        },
        Ok(r) => ResultadoValidacion {
            ruc_emisor: f.ruc_emisor.clone(),
            nombre_emisor: nombre,
            serie: f.serie.clone(),
            numero: f.numero.clone(),
            fecha_emision: f.fecha_emision.clone(),
            monto: f.monto,
            estado_cp: format!("HTTP {}", r.status()),
            estado_ruc: "-".into(),
            condicion_domicilio: "-".into(),
            valido: false,
            observaciones: "SUNAT rechazó la consulta".into(),
        },
        Err(e) => ResultadoValidacion {
            ruc_emisor: f.ruc_emisor.clone(),
            nombre_emisor: nombre,
            serie: f.serie.clone(),
            numero: f.numero.clone(),
            fecha_emision: f.fecha_emision.clone(),
            monto: f.monto,
            estado_cp: "ERROR RED".into(),
            estado_ruc: "-".into(),
            condicion_domicilio: "-".into(),
            valido: false,
            observaciones: format!("{e}"),
        },
    }
}